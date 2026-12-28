use crate::font;

// Prefix of Limine's RGB framebuffer descriptor.
#[repr(C)]
pub struct Screen {
    address: *mut u32,
    width: usize,
    height: usize,
    pitch: usize,
    bpp: u16,
    model: u8,
    red_size: u8,
    red: u8,
    green_size: u8,
    green: u8,
    blue_size: u8,
    blue: u8,
}

pub const W: usize = 12;
pub const H: usize = 20;
impl Screen {
    pub fn valid(&self) -> bool {
        self.bpp == 32
            && self.model == 1
            && self.width >= 640
            && self.height >= 400
            && !self.address.is_null()
            && self.address.is_aligned()
            && self.width <= self.pitch / 4
            && self.pitch.is_multiple_of(4)
            && self
                .height
                .checked_mul(self.pitch)
                .is_some_and(|n| n <= isize::MAX as usize)
            && [self.red_size, self.green_size, self.blue_size] == [8; 3]
            && [self.red, self.green, self.blue].iter().all(|&s| s <= 24)
    }
    pub fn cols(&self) -> usize {
        (self.width - 32) / W
    }
    pub fn rows(&self) -> usize {
        (self.height - 32) / H
    }
    fn color(&self, c: u32) -> u32 {
        ((c >> 16 & 255) << self.red) | ((c >> 8 & 255) << self.green) | ((c & 255) << self.blue)
    }
    fn pixel(&self, x: usize, y: usize) -> *mut u32 {
        debug_assert!(x < self.width && y < self.height);
        self.address.wrapping_add(y * (self.pitch / 4) + x)
    }
    pub fn clear(&self) {
        for y in 0..self.height {
            for x in 0..self.width {
                // The validated Limine mapping covers each visible pixel.
                unsafe { self.pixel(x, y).write_volatile(0) }
            }
        }
    }
    pub fn scroll(&self) {
        let end = 16 + self.rows() * H;
        for y in 16..end {
            for x in 16..16 + self.cols() * W {
                // Copy top to bottom so overlapping rows remain readable.
                unsafe {
                    let value = if y + H < end {
                        self.pixel(x, y + H).read_volatile()
                    } else {
                        0
                    };
                    self.pixel(x, y).write_volatile(value);
                }
            }
        }
    }
    pub fn cell(&self, col: usize, row: usize, ch: char, rgb: u32) {
        if col >= self.cols() || row >= self.rows() {
            return;
        }
        let glyph = font::glyph(ch);
        let ink = self.color(rgb);
        for x in 0..W {
            let bits = glyph.get(x / 2).copied().unwrap_or(0);
            for y in 0..H {
                let value = if bits & (1 << (y / 2)) != 0 { ink } else { 0 };
                // Cell bounds above keep both coordinates in the mapped region.
                unsafe {
                    self.pixel(16 + col * W + x, 16 + row * H + y)
                        .write_volatile(value)
                }
            }
        }
    }
}
