use super::{font, framebuffer::Screen};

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
        for x in 0..W {
            for y in 0..H {
                self.put_pixel(16 + col * W + x, 16 + row * H + y, 0)
            }
        }
        font::mask(font::Face::Mono, ch, |x, y, a| {
            if (0..W as i32).contains(&(x + 2)) && (0..H as i32).contains(&(y + 2)) {
                self.put_pixel(
                    16 + col * W + (x + 2) as usize,
                    16 + row * H + (y + 2) as usize,
                    super::color::mix(0, rgb, a),
                )
            }
        });
    }
}
