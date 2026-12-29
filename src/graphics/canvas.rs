use super::framebuffer::Screen;
use crate::memory::{Frame, Frames, PAGE};
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq)]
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
    pub fn union(self, b: Self) -> Self {
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        Self::new(
            x,
            y,
            self.right().max(b.right()) - x,
            self.bottom().max(b.bottom()) - y,
        )
    }
    pub fn pad(self, n: i32) -> Self {
        Self::new(self.x - n, self.y - n, self.w + 2 * n, self.h + 2 * n)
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
    pages: [Vec<Frame>; 3],
    offset: u64,
    count: usize,
    pub bounds: Rect,
    pub(super) clip: Rect,
    pub blur: i32,
    pub opacity: u8,
}

impl<'a> Canvas<'a> {
    pub fn capture(screen: &'a Screen, frames: &mut Frames) -> Option<Self> {
        let (w, h) = screen.dimensions();
        let count = w.checked_mul(h)?;
        let n = count.checked_mul(3)?.div_ceil(PIXELS);
        // Heap allocations cannot span 64 KiB banks. Each bank holds
        // 8192 page tokens, enough for one 3840x2160 RGBA plane.
        if count > 8192 * PIXELS || frames.usable - frames.used < n as u64 * PAGE {
            return None;
        }
        let mut pages = [Vec::new(), Vec::new(), Vec::new()];
        for (i, bank) in pages.iter_mut().enumerate() {
            bank.try_reserve_exact(n.saturating_sub(i * 8192).min(8192))
                .ok()?;
        }
        for i in 0..n {
            let Some(frame) = frames.take() else {
                for page in pages.into_iter().flatten() {
                    frames.release(page)
                }
                return None;
            };
            pages[i / 8192].push(frame);
        }
        let bounds = Rect::new(0, 0, w as i32, h as i32);
        let mut c = Self {
            screen,
            pages,
            offset: frames.offset,
            count,
            bounds,
            clip: bounds,
            blur: 7,
            opacity: 60,
        };
        for y in 0..h {
            for x in 0..w {
                c.store(count + y * w + x, screen.raw(x, y));
            }
        }
        Some(c)
    }

    fn address(&self, i: usize) -> *mut u32 {
        let n = i / PIXELS;
        let page = &self.pages[n / 8192][n % 8192];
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
    pub(crate) fn visible(&self, area: Rect) -> Rect {
        area.intersect(self.clip)
    }
    pub fn clipped(&mut self, area: Rect, paint: impl FnOnce(&mut Self)) {
        let old = self.clip;
        self.clip = old.intersect(area);
        paint(self);
        self.clip = old;
    }
    // Desktop scaling uses a smaller logical viewport in the existing pages.
    pub fn viewport(&mut self, b: Rect) {
        let (w, h) = self.screen.dimensions();
        assert!(
            b.x == 0 && b.y == 0 && b.w > 0 && b.h > 0 && b.w as usize <= w && b.h as usize <= h
        );
        self.bounds = b;
        self.clip = b;
    }
    fn physical(&self, x: i32, y: i32) -> (usize, usize) {
        let (w, h) = self.screen.dimensions();
        (
            (x as usize * w).div_ceil(self.bounds.w as usize),
            (y as usize * h).div_ceil(self.bounds.h as usize),
        )
    }
    fn resample(&self, x: usize, y: usize) -> u32 {
        let (w, h) = self.screen.dimensions();
        let stride = self.bounds.w as usize;
        let rows = self.bounds.h as usize;
        if (stride, rows) == (w, h) {
            return self.load(y * w + x);
        }
        let axis = |v: usize, n: usize, out: usize| {
            let q = ((2 * v + 1) * 128 * n / out)
                .saturating_sub(128)
                .min((n - 1) * 256);
            (q / 256, (q / 256 + 1).min(n - 1), q as u8)
        };
        let (x0, x1, fx) = axis(x, stride, w);
        let (y0, y1, fy) = axis(y, rows, h);
        let mix = super::color::mix;
        let row = |j| mix(self.load(j * stride + x0), self.load(j * stride + x1), fx);
        mix(row(y0), row(y1), fy)
    }
    pub fn present(&self, area: Rect) {
        let r = self.bounds.intersect(area);
        if r.w == 0 || r.h == 0 {
            return;
        }
        let (w, h) = self.screen.dimensions();
        if w != self.bounds.w as usize || h != self.bounds.h as usize {
            let r = self.bounds.intersect(r.pad(1));
            let (left, top) = self.physical(r.x, r.y);
            let (right, bottom) = self.physical(r.right(), r.bottom());
            for y in top..bottom {
                for x in left..right {
                    self.screen.write_raw(x, y, self.resample(x, y));
                }
            }
            return;
        }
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
        for page in self.pages.into_iter().flatten() {
            frames.release(page)
        }
    }
}

impl Canvas<'_> {
    // Reuse the second half of the frame pool as an immutable wallpaper cache.
    pub fn cache_background(&mut self) {
        for i in 0..(self.bounds.w * self.bounds.h) as usize {
            self.store(i + self.count, self.load(i))
        }
    }
    // One reusable transition surface. Only the active window or overlay
    // needs a snapshot, so opening multiple windows doesn't grow the heap.
    pub fn snapshot(&mut self, r: Rect) {
        let r = self.bounds.intersect(r);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = (y * self.bounds.w + x) as usize;
                self.store(2 * self.count + i, self.load(i));
            }
        }
    }
    pub fn composite(&mut self, src: Rect, dest: Rect, opacity: u8) {
        if opacity == 0 {
            return;
        }
        let area = self.visible(dest);
        for y in area.y..area.bottom() {
            let sy = src.y + y - dest.y;
            for x in area.x..area.right() {
                let sx = src.x + x - dest.x;
                if !self.bounds.contains(sx, sy) {
                    continue;
                }
                let i = (y * self.bounds.w + x) as usize;
                let p = self.load(2 * self.count + (sy * self.bounds.w + sx) as usize);
                self.store(
                    i,
                    if opacity == 255 {
                        p
                    } else {
                        super::color::mix(self.load(i), p, opacity)
                    },
                );
            }
        }
    }
    pub fn blend(&mut self, x: i32, y: i32, rgb: u32, alpha: u8) {
        if !self.clip.contains(x, y) || alpha == 0 {
            return;
        }
        let i = (y * self.bounds.w + x) as usize;
        let fg = self.screen.color(rgb);
        self.store(
            i,
            if alpha == 255 {
                fg
            } else {
                super::color::mix(self.load(i), fg, alpha)
            },
        );
    }

    // Separable 17-tap blur. The back plane remains the source for both
    // passes; the working plane holds just the intermediate horizontal pass.
    pub fn soften_background(&mut self, area: Rect) {
        let r = self.bounds.intersect(area);
        for y in (r.y - 8).max(0)..(r.bottom() + 8).min(self.bounds.h) {
            for x in r.x..r.right() {
                let mut sums = [0u32; 4];
                for d in -8i32..=8 {
                    let sx = (x + d).clamp(0, self.bounds.w - 1);
                    let p = self.load(self.count + (y * self.bounds.w + sx) as usize);
                    for (v, b) in sums.iter_mut().zip(p.to_le_bytes()) {
                        *v += u32::from(b) * (9 - d.unsigned_abs())
                    }
                }
                self.store(
                    (y * self.bounds.w + x) as usize,
                    u32::from_le_bytes(sums.map(|v| (v / 81) as u8)),
                );
            }
        }
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let mut sums = [0u32; 4];
                for d in -8i32..=8 {
                    let sy = (y + d).clamp(0, self.bounds.h - 1);
                    let p = self.load((sy * self.bounds.w + x) as usize);
                    for (v, b) in sums.iter_mut().zip(p.to_le_bytes()) {
                        *v += u32::from(b) * (9 - d.unsigned_abs())
                    }
                }
                self.store(
                    self.count + (y * self.bounds.w + x) as usize,
                    u32::from_le_bytes(sums.map(|v| (v / 81) as u8)),
                );
            }
        }
    }

    // Sample the cached wallpaper in its native channel order. Sampling
    // the live surface would make text change color when selected.
    pub fn bright(&self, r: Rect) -> bool {
        let a = self.bounds.intersect(r);
        let mut sum = 0u64;
        let mut n = 0u64;
        for y in (a.y..a.bottom()).step_by(2) {
            for x in (a.x..a.right()).step_by(2) {
                let p = self.load(self.count + (y * self.bounds.w + x) as usize);
                sum += u64::from(self.screen.luminance(p));
                n += 1;
            }
        }
        sum * 100 > n * 255 * 72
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

    // Sample the immutable native-color wallpaper, never an already composited
    // frame. Edge normals displace the samples towards the lens interior.
    // The caller supplies the local rise in sixteenths of a pixel.
    pub fn lens(&mut self, r: Rect, radius: i32, tint: u32, rise: impl Fn(i32) -> i32) {
        let radius = radius.min((r.w - 1) / 2).min((r.h - 1) / 2);
        if radius < 1 {
            return;
        }
        let area = self.clip.intersect(Rect::new(r.x, r.y - 8, r.w, r.h + 8));
        let tint = self.screen.color(tint);
        let light = self.screen.color(0xffffff);
        let red = self.screen.color(0xff0000);
        let blue = self.screen.color(0x0000ff);
        let mix = super::color::mix;
        let sample = |canvas: &Self, x: i32, y: i32| {
            let xx = x.clamp(0, canvas.bounds.w - 1);
            let yy = y.clamp(0, canvas.bounds.h - 1);
            canvas.load(canvas.count + (yy * canvas.bounds.w + xx) as usize)
        };
        for x in area.x..area.right() {
            let crest = rise(x).clamp(0, 128);
            let dx = 16 * (x - x.clamp(r.x + radius, r.right() - radius - 1));
            let top = (r.y + radius) * 16 - crest;
            let bottom = (r.bottom() - radius - 1) * 16;
            for y in area.y..area.bottom() {
                let dy = y * 16 - (y * 16).clamp(top, bottom);
                let distance = (dx * dx + dy * dy).isqrt();
                let inset = radius * 16 - distance;
                if inset < 0 {
                    continue;
                }
                let bend = (144 - inset).max(0);
                let sx = x - dx * bend * bend / (radius * 32768);
                let sy = y - dy * bend * bend / (radius * 32768);
                let blurred = if self.blur == 0 {
                    sample(self, sx, sy)
                } else {
                    let mut sum = [0u32; 4];
                    for j in [-self.blur, 0, self.blur] {
                        for i in [-self.blur, 0, self.blur] {
                            let source = sample(self, sx + i, sy + j);
                            let weight =
                                (if i == 0 { 2 } else { 1 }) * (if j == 0 { 2 } else { 1 });
                            for (acc, byte) in sum.iter_mut().zip(source.to_le_bytes()) {
                                *acc += u32::from(byte) * weight;
                            }
                        }
                    }
                    u32::from_le_bytes(sum.map(|v| (v / 16) as u8))
                };
                let index = (y * self.bounds.w + x) as usize;
                let back = self.load(index);
                // Separate the two outer colour bands only on the bevel.
                let mut refracted = blurred;
                if inset < 96 {
                    let ox = dx * 3 / (16 * radius);
                    let oy = dy * 3 / (16 * radius);
                    let split = (sample(self, sx - ox, sy - oy) & red)
                        | (blurred & !(red | blue))
                        | (sample(self, sx + ox, sy + oy) & blue);
                    refracted = mix(blurred, split, (96 - inset) as u8);
                }
                let frosted = mix(mix(refracted, back, 30), tint, self.opacity);
                let rim = (24 - inset).max(0);
                let sheen = (64 - inset).max(0);
                let highlight = 7 + rim * 5 + sheen * sheen / 128 + (-dy).max(0) / 12;
                let glass = mix(frosted, light, highlight as u8);
                self.store(index, mix(back, glass, ((inset + 6) * 16).min(255) as u8));
            }
        }
    }

    pub fn round(&mut self, r: Rect, radius: i32, color: u32, alpha: u8) {
        let radius = radius.min(r.w / 2).min(r.h / 2).clamp(0, 2048);
        let area = self.clip.intersect(r);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let dx = radius - (x - r.x).min(r.right() - 1 - x);
                let dy = radius - (y - r.y).min(r.bottom() - 1 - y);
                let mut opacity = alpha;
                if dx > 0 && dy > 0 {
                    // Sample just the curved boundary at subpixel centers.
                    let mut n = 0;
                    for a in [1, 3, 5, 7] {
                        for b in [1, 3, 5, 7] {
                            n += u32::from(
                                (8 * dx - a).pow(2) + (8 * dy - b).pow(2) <= (8 * radius).pow(2),
                            );
                        }
                    }
                    opacity = ((u32::from(alpha) * n + 8) / 16) as u8;
                }
                self.blend(x, y, color, opacity)
            }
        }
    }

    // Subpixel coverage for short vector strokes in icons and controls.
    pub fn stroke(&mut self, a: (i32, i32), b: (i32, i32), weight: i32, color: u32) {
        let (vx, vy) = (b.0 - a.0, b.1 - a.1);
        let den = (vx * vx + vy * vy).max(1);
        let pad = weight / 2 + 2;
        for y in a.1.min(b.1) - pad..=a.1.max(b.1) + pad {
            for x in a.0.min(b.0) - pad..=a.0.max(b.0) + pad {
                let (dx, dy) = (x - a.0, y - a.1);
                let t = ((dx * vx + dy * vy).clamp(0, den) * 256) / den;
                let distance = ((dx * 256 - t * vx).pow(2) + (dy * 256 - t * vy).pow(2)).isqrt();
                self.blend(
                    x,
                    y,
                    color,
                    ((weight + 1) * 128 - distance).clamp(0, 255) as u8,
                );
            }
        }
    }

    pub fn shadow(&mut self, r: Rect, radius: i32, spread: i32) {
        // Nested low-opacity contours. Skip the opaque interior.
        for d in (1..=spread).rev() {
            let a = Rect::new(r.x - d, r.y - d + spread / 3, r.w + 2 * d, r.h + 2 * d);
            let opacity = ((spread + 1 - d) * 16 / spread) as u8;
            for strip in [
                Rect::new(a.x, a.y, a.w, spread + radius),
                Rect::new(a.x, a.bottom() - spread - radius, a.w, spread + radius),
                Rect::new(a.x, a.y + spread + radius, d, a.h - 2 * (spread + radius)),
                Rect::new(
                    r.right(),
                    a.y + spread + radius,
                    d,
                    a.h - 2 * (spread + radius),
                ),
            ] {
                self.clipped(strip, |c| c.round(a, radius + d, 0x050811, opacity))
            }
        }
    }
}
impl Canvas<'_> {
    pub(super) fn cursor_bounds(&self, r: Rect) -> (usize, usize, usize, usize) {
        let (left, top) = self.physical(r.x, r.y);
        let (right, bottom) = self.physical(r.right(), r.bottom());
        (left, top, right - left, bottom - top)
    }
    pub(super) fn overlay(&self, x: usize, y: usize, rgb: u32, alpha: u8) {
        let (w, h) = self.screen.dimensions();
        if x < w && y < h {
            let pixel = super::color::mix(self.resample(x, y), self.screen.color(rgb), alpha);
            self.screen.write_raw(x, y, pixel);
        }
    }
}
