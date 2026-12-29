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

impl Screen {
    pub fn valid(&self) -> bool {
        self.bpp == 32
            && self.model == 1
            && self.width <= i32::MAX as usize
            && self.height <= i32::MAX as usize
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
            && [self.red, self.green, self.blue]
                .iter()
                .all(|&s| s <= 24 && s.is_multiple_of(8))
            && self.red.abs_diff(self.green) >= 8
            && self.red.abs_diff(self.blue) >= 8
            && self.green.abs_diff(self.blue) >= 8
    }
    pub fn describe(&self, out: &mut impl core::fmt::Write) {
        let _ = writeln!(
            out,
            "Display: {}x{}x{} pitch={} bytes={}\nRGB shifts: {}/{}/{} (8 bits each)",
            self.width,
            self.height,
            self.bpp,
            self.pitch,
            self.height * self.pitch,
            self.red,
            self.green,
            self.blue
        );
    }
    pub(super) fn raw(&self, x: usize, y: usize) -> u32 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        // Read one validated visible pixel, excluding scanline padding.
        unsafe { self.pixel(x, y).read_volatile() }
    }
    /// Caller guarantees a readable, contiguous run of n source pixels.
    pub(super) unsafe fn write_run(&self, x: usize, y: usize, src: *const u32, n: usize) {
        debug_assert!(y < self.height && x + n <= self.width);
        // The validated pitch maps this row. Explicit stores to video memory
        // must remain observable even when the CPU never reads them back.
        unsafe {
            core::arch::asm!("cld","rep movsd",inout("rsi")src=>_,inout("rdi")self.pixel(x,y)=>_,inout("rcx")n=>_,options(nostack))
        }
    }
    pub(super) fn write_raw(&self, x: usize, y: usize, value: u32) {
        if x < self.width && y < self.height {
            // Restore native pixel bits without translating channels twice.
            unsafe { self.pixel(x, y).write_volatile(value) }
        }
    }
    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    pub(super) fn color(&self, c: u32) -> u32 {
        ((c >> 16 & 255) << self.red) | ((c >> 8 & 255) << self.green) | ((c & 255) << self.blue)
    }
    pub(super) fn decode(&self, p: u32) -> u32 {
        ((p >> self.red & 255) << 16) | ((p >> self.green & 255) << 8) | (p >> self.blue & 255)
    }
    pub(super) fn luminance(&self, p: u32) -> u32 {
        let channel = |shift: u8| (p >> shift) & 255;
        (2126 * channel(self.red) + 7152 * channel(self.green) + 722 * channel(self.blue)) / 10000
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
    pub fn put_pixel(&self, x: usize, y: usize, rgb: u32) {
        if x < self.width && y < self.height {
            // Bound checked against the validated mapping.
            unsafe { self.pixel(x, y).write_volatile(self.color(rgb)) };
        }
    }

    pub fn shift_up(
        &self,
        x_range: core::ops::Range<usize>,
        y_range: core::ops::Range<usize>,
        amount: usize,
    ) {
        let end = y_range.end.min(self.height);
        for y in y_range.start..end {
            for x in x_range.start..x_range.end.min(self.width) {
                // Copy top to bottom so overlapping rows remain readable.
                unsafe {
                    let value = if amount < end - y {
                        self.pixel(x, y + amount).read_volatile()
                    } else {
                        0
                    };
                    self.pixel(x, y).write_volatile(value);
                }
            }
        }
    }
}
