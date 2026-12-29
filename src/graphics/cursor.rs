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
const fn coverage() -> [[(u8, u8); 14]; 20] {
    let mut result = [[(0, 0); 14]; 20];
    let mut y = 0;
    while y < 20 {
        let mut x = 0;
        while x < 14 {
            let mut body = 0;
            let mut edge = 0;
            let mut a = 0;
            while a < 4 {
                let mut b = 0;
                while b < 4 {
                    let u = x as i32 * 4 + a;
                    let v = y as i32 * 4 + b;
                    let tail = u * 2 - v + 24;
                    let inner =
                        (u >= 4 && matches!(v, 10..=49) && u * 5 <= v * 4 - 16 && u + v <= 87)
                            || (matches!(tail, 17..=23) && matches!(v, 42..=69));
                    let outer = (u * 5 <= v * 4 + 4 && v <= 55 && u + v <= 100)
                        || (matches!(tail, 10..=30) && matches!(v, 44..=74));
                    if inner {
                        body += 1
                    } else if outer {
                        edge += 1
                    }
                    b += 1;
                }
                a += 1;
            }
            let n = body + edge;
            if n > 0 {
                result[y][x] = ((body * 255 / n) as u8, (n * 255 / 16) as u8);
            }
            x += 1;
        }
        y += 1;
    }
    result[0][0] = (0, 255);
    result
}
static MASK: [[(u8, u8); 14]; 20] = coverage();
pub fn draw(c: &Canvas<'_>, p: Pointer) {
    for (y, row) in MASK.iter().enumerate() {
        for (x, &(shade, opacity)) in row.iter().enumerate() {
            if opacity != 0 {
                c.overlay(
                    p.x + x as i32,
                    p.y + y as i32,
                    mix(TEXT, BACKGROUND, shade),
                    opacity,
                );
            }
        }
    }
}
