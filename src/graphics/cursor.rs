use super::{
    canvas::{Canvas, Rect},
    color::{mix, BACKGROUND, TEXT},
};
use crate::mouse::Pointer;

pub fn erase(c: &Canvas<'_>, p: Pointer) {
    c.present(Rect::new(p.x, p.y, 14, 20));
}

// Supersampled arrow with a contrasting perimeter, composited against the
// clean buffered image so repeated cursor draws cannot accumulate opacity.
pub fn draw(c: &Canvas<'_>, p: Pointer) {
    for y in 0..20 {
        for x in 0..14 {
            let mut body = 0;
            let mut edge = 0;
            for a in 0..4 {
                for b in 0..4 {
                    let u = x * 4 + a;
                    let v = y * 4 + b;
                    let tail = u * 2 - v + 24;
                    let inner =
                        (u >= 4 && (10..=49).contains(&v) && u * 5 <= v * 4 - 16 && u + v <= 87)
                            || ((17..=23).contains(&tail) && (42..=69).contains(&v));
                    let outer = (u * 5 <= v * 4 + 4 && v <= 55 && u + v <= 100)
                        || ((10..=30).contains(&tail) && (44..=74).contains(&v));
                    if inner {
                        body += 1
                    } else if outer {
                        edge += 1
                    }
                }
            }
            let n = body + edge;
            if n > 0 {
                let color = if x == 0 && y == 0 {
                    TEXT
                } else {
                    mix(TEXT, BACKGROUND, (body * 255 / n) as u8)
                };
                let opacity = if x == 0 && y == 0 {
                    255
                } else {
                    (n * 255 / 16) as u8
                };
                c.overlay(p.x + x, p.y + y, color, opacity)
            }
        }
    }
}
