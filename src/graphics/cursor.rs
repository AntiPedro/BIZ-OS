use super::{
    canvas::{Canvas, Rect},
    color::{BACKGROUND, TEXT},
};
use crate::mouse::Pointer;

// Overlay lives only on the scanout surface. Re-present the clean scene
// under the previous position before drawing the new pointer.
pub fn erase(c: &Canvas<'_>, p: Pointer) {
    c.present(Rect::new(p.x, p.y, 12, 17));
}
pub fn draw(c: &Canvas<'_>, p: Pointer) {
    for y in 0..17 {
        let width = if y < 12 { y * 3 / 4 + 1 } else { 3 };
        let left = if y < 12 { 0 } else { 4 + (y - 12) / 2 };
        for x in 0..width {
            let ink = if x == 0 || x == width - 1 || y == 16 {
                TEXT
            } else {
                BACKGROUND
            };
            c.screen
                .put_pixel(p.x as usize + left + x, p.y as usize + y, ink);
        }
    }
}
