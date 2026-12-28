use crate::{font, framebuffer::Screen};

const W: usize = 12;
const H: usize = 20;

impl Screen {
    pub fn cols(&self) -> usize {
        (self.dimensions().0 - 32) / W
    }
    pub fn rows(&self) -> usize {
        (self.dimensions().1 - 32) / H
    }
    pub fn scroll(&self) {
        self.shift_up(16..16 + self.cols() * W, 16..16 + self.rows() * H, H);
    }
    pub fn cell(&self, col: usize, row: usize, ch: char, rgb: u32) {
        if col >= self.cols() || row >= self.rows() {
            return;
        }
        let glyph = font::glyph(ch);
        let ink = rgb;
        for x in 0..W {
            let bits = glyph.get(x / 2).copied().unwrap_or(0);
            for y in 0..H {
                let value = if bits & (1 << (y / 2)) != 0 { ink } else { 0 };
                self.put_pixel(16 + col * W + x, 16 + row * H + y, value);
            }
        }
    }
}
