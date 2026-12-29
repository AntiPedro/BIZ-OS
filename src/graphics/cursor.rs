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
    raster(c, p, |x, y, rgb, alpha| c.overlay(x, y, rgb, alpha))
}
pub(super) fn raster(c: &Canvas<'_>, p: Pointer, mut paint: impl FnMut(usize, usize, u32, u8)) {
    if !c.bounds.contains(p.x, p.y) {
        return;
    }
    // Sample coverage at physical pixel centers, including fractional UI scales.
    let (left, top, w, h) = c.cursor_bounds(Rect::new(p.x, p.y, 14, 20));
    let axis = |v: usize, size: usize, out: usize| {
        let t = ((2 * v + 1) * size * 128 / out)
            .saturating_sub(128)
            .min((size - 1) * 256);
        (t >> 8, ((t >> 8) + 1).min(size - 1), t as u8)
    };
    let sample = |x: usize, y: usize| {
        let (shade, alpha) = MASK[y][x];
        (u32::from(alpha) << 24) | mix(TEXT, BACKGROUND, shade)
    };
    for y in 0..h {
        let (a, b, fy) = axis(y, 20, h);
        for x in 0..w {
            let (u, v, fx) = axis(x, 14, w);
            let row = |j| mix(sample(u, j), sample(v, j), fx);
            let value = mix(row(a), row(b), fy);
            let alpha = (value >> 24) as u8;
            if alpha != 0 {
                paint(left + x, top + y, value & 0xffffff, alpha);
            }
        }
    }
}
