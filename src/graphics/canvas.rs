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
    clip: Rect,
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
