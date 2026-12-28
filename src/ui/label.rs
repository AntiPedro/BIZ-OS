use crate::graphics::{
    canvas::Canvas,
    font::{self, Face},
};
pub fn label(c: &mut Canvas<'_>, x: i32, y: i32, text: &str, color: u32) {
    font::draw(c, x, y, text, color, Face::Body)
}
pub fn center(c: &mut Canvas<'_>, x: i32, y: i32, text: &str, color: u32, face: Face) {
    font::draw(c, x - font::width(face, text) / 2, y, text, color, face)
}
