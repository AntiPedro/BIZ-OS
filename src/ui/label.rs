use crate::graphics::{canvas::Canvas, font};
// Compact rendition of Bız OS bitmap glyphs.
pub fn label(c: &mut Canvas<'_>, x: i32, y: i32, text: &str, color: u32) {
    for (i, ch) in text.chars().enumerate() {
        for (col, bits) in font::glyph(ch).into_iter().enumerate() {
            for j in 0..14 {
                if bits & (1 << (j * 10 / 14)) != 0 {
                    c.pixel(x + i as i32 * 8 + col as i32, y + j, color)
                }
            }
        }
    }
}
