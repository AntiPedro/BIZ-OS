use crate::graphics::canvas::{Canvas, Rect};
pub fn panel(c: &mut Canvas<'_>, r: Rect, radius: i32, rgb: u32, opacity: u8) {
    c.round(r, radius, rgb, opacity)
}
