use super::framebuffer::Screen;
use crate::memory::{Frame, Frames, PAGE};
use alloc::vec::Vec;

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> i32 {
        self.x.saturating_add(self.w)
    }
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.h)
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
    pub fn intersect(self, b: Self) -> Self {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        Self::new(
            x,
            y,
            self.right().min(b.right()).saturating_sub(x).max(0),
            self.bottom().min(b.bottom()).saturating_sub(y).max(0),
        )
    }
}

const PIXELS: usize = PAGE as usize / 4;
pub struct Canvas<'a> {
    pub screen: &'a Screen,
    pages: Vec<Frame>,
    offset: u64,
    count: usize,
    pub bounds: Rect,
    pub(super) clip: Rect,
}

impl<'a> Canvas<'a> {
    pub fn capture(screen: &'a Screen, frames: &mut Frames) -> Option<Self> {
        let (w, h) = screen.dimensions();
        let count = w.checked_mul(h)?;
        let n = count.checked_mul(2)?.div_ceil(PIXELS);
        // Reserve at most 24 KiB of the 64 KiB heap for page handles.
        if n > 3072 || frames.usable - frames.used < n as u64 * PAGE {
            return None;
        }
        let mut pages = Vec::new();
        pages.try_reserve_exact(n).ok()?;
        for _ in 0..n {
            let Some(frame) = frames.take() else {
                for page in pages {
                    frames.release(page)
                }
                return None;
            };
            pages.push(frame);
        }
        let bounds = Rect::new(0, 0, w as i32, h as i32);
        let mut c = Self {
            screen,
            pages,
            offset: frames.offset,
            count,
            bounds,
            clip: bounds,
        };
        for y in 0..h {
            for x in 0..w {
                c.store(count + y * w + x, screen.raw(x, y));
            }
        }
        Some(c)
    }

    fn address(&self, i: usize) -> *mut u32 {
        let page = &self.pages[i / PIXELS];
        ((self.offset + page.address()) as *mut u32).wrapping_add(i % PIXELS)
    }
    fn store(&mut self, i: usize, value: u32) {
        // Each index selects an owned frame and an aligned word inside it.
        unsafe { self.address(i).write(value) }
    }
    fn load(&self, i: usize) -> u32 {
        // Frames are zeroed by Frames::take and retained until finish.
        unsafe { self.address(i).read() }
    }
    pub fn pixel(&mut self, x: i32, y: i32, rgb: u32) {
        if self.clip.contains(x, y) {
            self.store(
                y as usize * self.bounds.w as usize + x as usize,
                self.screen.color(rgb),
            );
        }
    }
    pub fn clipped(&mut self, area: Rect, paint: impl FnOnce(&mut Self)) {
        let old = self.clip;
        self.clip = old.intersect(area);
        paint(self);
        self.clip = old;
    }
    pub fn present(&self, area: Rect) {
        let r = self.bounds.intersect(area);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = y as usize * self.bounds.w as usize + x as usize;
                self.screen.write_raw(x as usize, y as usize, self.load(i));
            }
        }
    }
    pub fn finish(self, frames: &mut Frames) {
        let (w, h) = self.screen.dimensions();
        for y in 0..h {
            for x in 0..w {
                self.screen
                    .write_raw(x, y, self.load(self.count + y * w + x));
            }
        }
        for page in self.pages {
            frames.release(page)
        }
    }
}

impl Canvas<'_> {
    // Reuse the second half of the frame pool as an immutable wallpaper cache.
    pub fn cache_background(&mut self) {
        for i in 0..self.count {
            self.store(i + self.count, self.load(i))
        }
    }
    // A nine-tap box filter, computed only on theme changes. Read the
    // original scene and write the cached plane so samples never feed back.
    pub fn soften_background(&mut self, area: Rect) {
        let r = self.bounds.intersect(area);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let mut sums = [0u32; 4];
                for dy in [-5, 0, 5] {
                    for dx in [-5, 0, 5] {
                        let sx = (x + dx).clamp(0, self.bounds.w - 1);
                        let sy = (y + dy).clamp(0, self.bounds.h - 1);
                        let p = self.load((sy * self.bounds.w + sx) as usize);
                        for (sum, byte) in sums.iter_mut().zip(p.to_le_bytes()) {
                            *sum += u32::from(byte);
                        }
                    }
                }
                let pixel = u32::from_le_bytes(sums.map(|v| (v / 9) as u8));
                self.store(self.count + (y * self.bounds.w + x) as usize, pixel);
            }
        }
    }
    pub fn restore(&mut self, r: Rect) {
        let r = self.clip.intersect(r);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = (y * self.bounds.w + x) as usize;
                self.store(i, self.load(i + self.count));
            }
        }
    }
    pub fn round(&mut self, r: Rect, radius: i32, color: u32, alpha: u8) {
        let radius = radius.min(r.w / 2).min(r.h / 2).max(0);
        let area = self.clip.intersect(r);
        let fg = self.screen.color(color);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let dx = (radius - (x - r.x).min(r.right() - 1 - x)).max(0);
                let dy = (radius - (y - r.y).min(r.bottom() - 1 - y)).max(0);
                if dx * dx + dy * dy > radius * radius {
                    continue;
                }
                let i = (y * self.bounds.w + x) as usize;
                let value = if alpha == 255 {
                    fg
                } else {
                    let bg = self.load(i);
                    let a = u32::from(alpha);
                    let mut v = 0;
                    for s in [0, 8, 16, 24] {
                        v |= ((((bg >> s) & 255) * (255 - a) + ((fg >> s) & 255) * a) / 255) << s
                    }
                    v
                };
                self.store(i, value);
            }
        }
    }
}
