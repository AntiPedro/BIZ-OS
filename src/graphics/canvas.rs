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
    pages: [Vec<Frame>; 4],
    target: Option<(Rect, usize)>,
    cached_scene: Option<Rect>,
    offset: u64,
    count: usize,
    pub bounds: Rect,
    pub(super) clip: Rect,
    pub blur: i32,
    pub opacity: u8,
    pub lcd: bool,
    pub hd: bool,
}

impl<'a> Canvas<'a> {
    pub fn capture(screen: &'a Screen, frames: &mut Frames) -> Option<Self> {
        let (w, h) = screen.dimensions();
        let count = w.checked_mul(h)?;
        let surface_pixels = count.min(2048 * PIXELS);
        let n = (count.checked_mul(3)?.checked_add(surface_pixels)?).div_ceil(PIXELS);
        // Heap allocations cannot span 64 KiB banks. Each bank holds
        // 8192 page tokens, enough for one 3840x2160 RGBA plane.
        if count > 8192 * PIXELS || frames.usable - frames.used < n as u64 * PAGE {
            return None;
        }
        let mut pages = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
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
            target: None,
            cached_scene: None,
            offset: frames.offset,
            count,
            bounds,
            clip: bounds,
            blur: 7,
            opacity: 60,
            lcd: false,
            hd: false,
        };
        for y in 0..h {
            for x in 0..w {
                c.store(count + y * w + x, screen.raw(x, y));
            }
        }
        Some(c)
    }

    // Each visible client gets a disjoint damage surface for this pass.
    // Decorations stay on the composition plane. Overflow draws directly.
    // Render even occluded clients from current model data. One strip at
    // a time fits the existing scratch plane, including 4K full-screen apps.
    pub fn thumbnail(&mut self, source: Rect, area: Rect, paper: u32, paint: impl Fn(&mut Self)) {
        let src = self.bounds.intersect(source);
        if self.target.is_some() || src.w <= 0 || src.h <= 0 || area.w <= 0 || area.h <= 0 {
            return;
        }
        let w = area.w.min(area.h * src.w / src.h).max(1);
        let h = area.h.min(area.w * src.h / src.w).max(1);
        let dest = Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h);
        let out = self.visible(dest);
        if out.w == 0 || out.h == 0 {
            return;
        }
        self.cached_scene = None;
        let base = self.count * 3;
        let rows = (self.count.min(2048 * PIXELS) / src.w as usize) as i32;
        if rows == 0 {
            return;
        }
        let (clip, hd, lcd) = (self.clip, self.hd, self.lcd);
        let mut y = out.y;
        while y < out.bottom() {
            let sy = src.y + (y - dest.y) * src.h / h;
            let band = Rect::new(src.x, sy, src.w, rows.min(src.bottom() - sy));
            self.target = Some((band, base));
            self.clip = band;
            self.hd = false;
            self.lcd = false;
            self.fill(band, paper);
            paint(self);
            self.target = None;
            self.clip = clip;
            self.hd = hd;
            self.lcd = lcd;
            while y < out.bottom() {
                let row = src.y + (y - dest.y) * src.h / h - band.y;
                // Average each source footprint. Start the next strip at
                // this row if the footprint would straddle its boundary.
                let end = (src.y + (y - dest.y + 1) * src.h / h - band.y).max(row + 1);
                if row >= band.h || (end > band.h && row > 0) {
                    break;
                }
                let bottom = end.min(band.h);
                for x in out.x..out.right() {
                    let col = (x - dest.x) * src.w / w;
                    let right = ((x - dest.x + 1) * src.w / w).max(col + 1);
                    let mut sums = [0u32; 4];
                    for j in row..bottom {
                        for k in col..right {
                            let p = self.load(base + (j * src.w + k) as usize);
                            for (sum, byte) in sums.iter_mut().zip(p.to_le_bytes()) {
                                *sum += u32::from(byte);
                            }
                        }
                    }
                    let count = ((bottom - row) * (right - col)) as u32;
                    let pixel =
                        u32::from_le_bytes(sums.map(|sum| ((sum + count / 2) / count) as u8));
                    self.store((y * self.bounds.w + x) as usize, pixel);
                }
                y += 1;
            }
        }
    }
    pub fn client(&mut self, window: Rect, used: &mut usize, paint: impl FnOnce(&mut Self)) {
        self.cached_scene = None;
        let r = self.visible(Rect::new(
            window.x + 14,
            window.y + 33,
            window.w - 28,
            window.h - 47,
        ));
        let len = (r.w * r.h) as usize;
        if len == 0 || len > self.count.min(2048 * PIXELS) - *used {
            paint(self);
            return;
        }
        let base = self.count * 3 + *used;
        *used += len;
        self.target = Some((r, base));
        paint(self);
        self.target = None;
        for y in 0..r.h {
            let dst = ((r.y + y) * self.bounds.w + r.x) as usize;
            let src = base + (y * r.w) as usize;
            self.copy_row(src, dst, r.w as usize);
        }
    }
    // Split at both physical frame boundaries. Source and destination
    // belong to disjoint planes and no window redirection is active.
    fn copy_row(&mut self, mut src: usize, mut dst: usize, mut len: usize) {
        debug_assert!(self.target.is_none());
        while len != 0 {
            let n = len.min(PIXELS - src % PIXELS).min(PIXELS - dst % PIXELS);
            // Both spans fit their respective owned, aligned pages.
            unsafe { core::ptr::copy_nonoverlapping(self.address(src), self.address(dst), n) }
            len -= n;
            src += n;
            dst += n;
        }
    }
    fn address(&self, i: usize) -> *mut u32 {
        let mut i = i;
        if let Some((r, base)) = self.target {
            if i < self.count {
                let x = i as i32 % self.bounds.w;
                let y = i as i32 / self.bounds.w;
                if r.contains(x, y) {
                    i = base + ((y - r.y) * r.w + x - r.x) as usize;
                }
            }
        }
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
    // Direct native XRGB runs into pinned DMA memory without per-pixel decoding.
    pub(super) fn native_xrgb(&self) -> bool {
        self.screen.dimensions() == (self.bounds.w as usize, self.bounds.h as usize)
            && self.screen.color(0x123456) == 0x123456
            && self.target.is_none()
    }
    /// Destination is a disjoint, CPU-owned DMA page at the same pixel offset.
    pub(super) unsafe fn stage_run(&self, start: usize, dst: *mut u32, n: usize) -> bool {
        debug_assert!(start % PIXELS + n <= PIXELS && start + n <= self.count);
        // The caller splits the run at the page and scanline boundaries.
        // SAFETY: the zero-initialized backing page is CPU-owned until submit.
        // Compare only the current page run. Never read the display MMIO.
        unsafe {
            let from = core::slice::from_raw_parts(self.address(start), n);
            let to = core::slice::from_raw_parts_mut(dst, n);
            if from == to {
                return false;
            }
            to.copy_from_slice(from);
        }
        true
    }
    pub(crate) fn sample_view(&self, x: (usize, usize), y: (usize, usize)) -> u32 {
        let (w, h) = self.screen.dimensions();
        self.output_rgb((x.0 * w / x.1).min(w - 1), (y.0 * h / y.1).min(h - 1))
    }
    pub(super) fn output_rgb(&self, x: usize, y: usize) -> u32 {
        self.screen.decode(self.resample(x, y))
    }
    pub(super) fn output_region(&self, area: Rect) -> Rect {
        let area = area.pad(1).intersect(self.bounds);
        let (x, y, w, h) = self.cursor_bounds(area);
        Rect::new(x as i32, y as i32, w as i32, h as i32)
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
        // The viewport, background and transition copy fit in two planes
        // at 150% or above. Use the third plane for native subpixel detail.
        self.hd = w <= b.w as usize * 2
            && h <= b.h as usize * 2
            && (b.w * b.h) as usize * 2 <= self.count
            && self.screen.color(0xffffff) == 0xffffff;
        self.cached_scene = None;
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
    fn snapshot_base(&self) -> usize {
        if self.hd {
            self.count + (self.bounds.w * self.bounds.h) as usize
        } else {
            2 * self.count
        }
    }
    // The high byte marks logical pixels with a physical-resolution overlay.
    // Ordinary store and blend operations clear it, invalidating stale glyphs.
    pub(super) fn detail(&mut self, x: i32, y: i32, ink: u32, coverage: [u8; 4]) {
        self.detail_rgba(x, y, coverage.map(|a| (ink, a)));
    }
    pub(crate) fn detail_rgba(&mut self, x: i32, y: i32, pixels: [(u32, u8); 4]) {
        if !self.clip.contains(x, y) {
            return;
        }
        let i = (y * self.bounds.w + x) as usize;
        let bg = self.load(i);
        let (l, t, w, h) = self.cursor_bounds(Rect::new(x, y, 1, 1));
        let stride = self.screen.dimensions().0;
        let mut total = 0u64;
        let expand = |p: u32| {
            u64::from(p & 255)
                | (u64::from((p >> 8) & 255) << 16)
                | (u64::from((p >> 16) & 255) << 32)
        };
        let pack = |v: u64| ((v & 255) | ((v >> 8) & 0xff00) | ((v >> 16) & 0xff0000)) as u32;
        for dy in 0..h {
            for dx in 0..w {
                let idx = 2 * self.count + (t + dy) * stride + l + dx;
                let old = if bg >> 24 == 255 { self.load(idx) } else { bg };
                let mut sum = 0;
                for sy in 0..2 / h {
                    for sx in 0..2 / w {
                        let (ink, a) = pixels[2 * (dy + sy) + dx + sx];
                        sum += expand(super::color::mix(old, self.screen.color(ink), a));
                    }
                }
                total += sum;
                self.store(idx, pack(sum * (w * h) as u64 / 4));
            }
        }
        self.store(i, pack(total / 4) | 0xff000000);
    }
    pub(super) fn lcd_pixel(&mut self, x: i32, y: i32, rgb: u32, alpha: [u8; 3]) {
        if !self.clip.contains(x, y) {
            return;
        }
        let i = (y * self.bounds.w + x) as usize;
        let bg = self.load(i);
        let fg = self.screen.color(rgb);
        let mut out = 0;
        for (mask, a) in [0xff0000, 0xff00, 0xff].into_iter().zip(alpha) {
            out |= super::color::mix(bg, fg, a) & self.screen.color(mask);
        }
        self.store(i, out);
    }
    fn resample(&self, x: usize, y: usize) -> u32 {
        let (w, h) = self.screen.dimensions();
        let stride = self.bounds.w as usize;
        let rows = self.bounds.h as usize;
        if (stride, rows) == (w, h) {
            return self.load(y * w + x);
        }
        if self.hd && self.load((y * rows / h) * stride + x * stride / w) >> 24 == 255 {
            return self.load(2 * self.count + y * w + x);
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
            let mut x = r.x as usize;
            while x < r.right() as usize {
                let i = y as usize * w + x;
                let n = (r.right() as usize - x).min(PIXELS - i % PIXELS);
                // This run cannot cross a page or the visible row boundary.
                unsafe { self.screen.write_run(x, y as usize, self.address(i), n) }
                x += n;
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
        self.copy_row(0, self.count, (self.bounds.w * self.bounds.h) as usize);
    }
    // One reusable transition surface. Only the active window or overlay
    // needs a snapshot, so opening multiple windows doesn't grow the heap.
    // After clients and glass finish, their temporary plane is free until
    // the next scene composition. Never cache HD overlay markers.
    pub fn cache_scene(&mut self, area: Option<Rect>) {
        self.cached_scene = None;
        let Some(r) = area else { return };
        if self.hd
            || self.target.is_some()
            || r.w <= 0
            || r.h <= 0
            || self.visible(r) != r
            || self.bounds.intersect(r) != r
            || (r.w * r.h) as usize > self.count.min(2048 * PIXELS)
        {
            return;
        }
        self.scene_rows(r, false);
        self.cached_scene = Some(r);
    }
    fn scene_rows(&mut self, r: Rect, restore: bool) {
        for row in 0..r.h {
            let screen = ((r.y + row) * self.bounds.w + r.x) as usize;
            let scratch = 3 * self.count + (row * r.w) as usize;
            if restore {
                self.copy_row(scratch, screen, r.w as usize);
            } else {
                self.copy_row(screen, scratch, r.w as usize);
            }
        }
    }
    pub fn restore_scene(&mut self, r: Rect) -> bool {
        if self.cached_scene != Some(r) || self.target.is_some() {
            return false;
        }
        self.scene_rows(r, true);
        true
    }
    pub fn snapshot(&mut self, r: Rect) {
        self.cached_scene = None;
        let r = self.bounds.intersect(r);
        for y in r.y..r.bottom() {
            if !self.hd && self.target.is_none() {
                let i = (y * self.bounds.w + r.x) as usize;
                self.copy_row(i, self.snapshot_base() + i, r.w as usize);
                continue;
            }
            for x in r.x..r.right() {
                let i = (y * self.bounds.w + x) as usize;
                self.store(
                    self.snapshot_base() + i,
                    self.load(i) & self.screen.color(0xffffff),
                );
            }
        }
    }
    pub fn composite(&mut self, src: Rect, dest: Rect, opacity: u8) {
        if opacity == 0 || dest.w <= 0 || dest.h <= 0 {
            return;
        }
        let area = self.visible(dest);
        if src == dest && !self.hd && self.target.is_none() && opacity != 255 && area.w > 0 {
            for y in area.y..area.bottom() {
                let mut i = (y * self.bounds.w + area.x) as usize;
                let end = i + area.w as usize;
                while i < end {
                    let other = self.snapshot_base() + i;
                    let n = (end - i)
                        .min(PIXELS - i % PIXELS)
                        .min(PIXELS - other % PIXELS);
                    // Both spans are clipped to the viewport and their current
                    // frame. Snapshot and composition occupy disjoint planes.
                    unsafe {
                        let dst = core::slice::from_raw_parts_mut(self.address(i), n);
                        let old = core::slice::from_raw_parts(self.address(other), n);
                        for (out, &pixel) in dst.iter_mut().zip(old) {
                            *out = super::color::mix(*out, pixel, opacity);
                        }
                    }
                    i += n;
                }
            }
            return;
        }
        if opacity == 255
            && !self.hd
            && self.target.is_none()
            && src.w == dest.w
            && src.h == dest.h
            && self.bounds.intersect(src) == src
            && area.w > 0
            && area.h > 0
        {
            for y in area.y..area.bottom() {
                let from =
                    ((src.y + y - dest.y) * self.bounds.w + src.x + area.x - dest.x) as usize;
                let to = (y * self.bounds.w + area.x) as usize;
                self.copy_row(self.snapshot_base() + from, to, area.w as usize);
            }
            return;
        }
        for y in area.y..area.bottom() {
            let sy = src.y + (y - dest.y) * src.h / dest.h;
            for x in area.x..area.right() {
                let sx = src.x
                    + if src.w == dest.w {
                        x - dest.x
                    } else {
                        (x - dest.x) * src.w / dest.w
                    };
                if !self.bounds.contains(sx, sy) {
                    continue;
                }
                let i = (y * self.bounds.w + x) as usize;
                let p = self.load(self.snapshot_base() + (sy * self.bounds.w + sx) as usize);
                self.store(
                    i,
                    if opacity == 255 {
                        p & self.screen.color(0xffffff)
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
                super::color::mix(self.load(i), fg, alpha) & self.screen.color(0xffffff)
            },
        );
    }

    // Separable Gaussian kernel. Weights sum to 256. The back plane remains the source for both
    // passes; the working plane holds just the intermediate horizontal pass.
    pub fn soften_background(&mut self, area: Rect) {
        const WEIGHTS: [u32; 9] = [30, 29, 26, 21, 15, 10, 6, 4, 2];
        let r = self.bounds.intersect(area);
        for y in (r.y - 8).max(0)..(r.bottom() + 8).min(self.bounds.h) {
            for x in r.x..r.right() {
                let mut sums = [0u32; 4];
                for d in -8i32..=8 {
                    let sx = (x + d).clamp(0, self.bounds.w - 1);
                    let p = self.load(self.count + (y * self.bounds.w + sx) as usize);
                    for (v, b) in sums.iter_mut().zip(p.to_le_bytes()) {
                        *v += u32::from(b) * WEIGHTS[d.unsigned_abs() as usize]
                    }
                }
                self.store(
                    (y * self.bounds.w + x) as usize,
                    u32::from_le_bytes(sums.map(|v| ((v + 128) >> 8) as u8)),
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
                        *v += u32::from(b) * WEIGHTS[d.unsigned_abs() as usize]
                    }
                }
                self.store(
                    self.count + (y * self.bounds.w + x) as usize,
                    u32::from_le_bytes(sums.map(|v| ((v + 128) >> 8) as u8)),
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
            let i = (y * self.bounds.w + r.x) as usize;
            self.copy_row(i + self.count, i, r.w as usize);
        }
    }

    // Freeze lower layers before sampling to avoid feedback. Edge normals displace the samples towards the lens interior.
    // The caller supplies the local rise in sixteenths of a pixel.
    pub fn lens(&mut self, r: Rect, radius: i32, tint: u32, rise: impl Fn(i32) -> i32) {
        self.cached_scene = None;
        let radius = radius.min((r.w - 1) / 2).min((r.h - 1) / 2);
        if radius < 1 {
            return;
        }
        let area = self.clip.intersect(Rect::new(r.x, r.y - 8, r.w, r.h + 8));
        if area.w == 0 || area.h == 0 {
            return;
        }
        // Snapshot the already composed layers before refraction. A client
        // slice is temporarily reusable before painting its opaque interior.
        let sample_area = self.visible(area.pad(self.blur + 12));
        let base = self.count * 3;
        let live = self.target.is_none()
            && (sample_area.w * sample_area.h) as usize <= self.count.min(2048 * PIXELS);
        if live {
            for row in 0..sample_area.h {
                let src = ((sample_area.y + row) * self.bounds.w + sample_area.x) as usize;
                self.copy_row(
                    src,
                    base + (row * sample_area.w) as usize,
                    sample_area.w as usize,
                );
            }
        }
        let tint = self.screen.color(tint);
        let light = self.screen.color(0xffffff);
        let red = self.screen.color(0xff0000);
        let blue = self.screen.color(0x0000ff);
        let mix = super::color::mix;
        let sample = |canvas: &Self, x: i32, y: i32| {
            if live {
                let col = x.clamp(sample_area.x, sample_area.right() - 1) - sample_area.x;
                let row = y.clamp(sample_area.y, sample_area.bottom() - 1) - sample_area.y;
                return canvas.load(base + (row * sample_area.w + col) as usize)
                    & canvas.screen.color(0xffffff);
            }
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
                    // Red and blue have eight unused bits between lanes.
                    // Total kernel weight 16 bounds each sum at 4080.
                    let (mut rb, mut green) = (0u32, 0u32);
                    for j in [-self.blur, 0, self.blur] {
                        for i in [-self.blur, 0, self.blur] {
                            let p = sample(self, sx + i, sy + j);
                            let shift = u32::from(i == 0) + u32::from(j == 0);
                            rb += (p & 0xff00ff) << shift;
                            green += (p & 0xff00) << shift;
                        }
                    }
                    ((rb >> 4) & 0xff00ff) | ((green >> 4) & 0xff00)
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
                // The glint follows the lens normal. Shade the lower edge.
                let specular = ((-dy - dx / 2).max(0) * sheen / (radius * 28)).min(36);
                let highlight = (5 + rim * 4 + sheen * sheen / 128 + specular).min(255);
                let frosted = mix(
                    frosted,
                    0,
                    (dy.max(0) * sheen / (radius * 36)).min(28) as u8,
                );
                let glass = mix(frosted, light, highlight as u8);
                self.store(index, mix(back, glass, ((inset + 6) * 16).min(255) as u8));
            }
        }
    }

    // The shell profile extends 1.6 radii. Restrict the lookup to corners.
    pub fn window_layer(&mut self, r: Rect, mask: &[[u8; 20]; 20], color: u32, alpha: u8) {
        let area = self.visible(r);
        let raw = self.screen.color(color);
        for y in area.y..area.bottom() {
            let dy = (y - r.y).min(r.bottom() - 1 - y) as usize;
            for x in area.x..area.right() {
                let dx = (x - r.x).min(r.right() - 1 - x) as usize;
                if dx < 20 && dy < 20 {
                    self.blend(
                        x,
                        y,
                        color,
                        ((u16::from(mask[dy][dx]) * u16::from(alpha) + 127) / 255) as u8,
                    );
                } else if alpha == 255 {
                    self.store((y * self.bounds.w + x) as usize, raw);
                } else {
                    self.blend(x, y, color, alpha);
                }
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
                    // Only boundary pixels need the 8x8 coverage grid.
                    let rr = radius * radius;
                    if (dx - 1).pow(2) + (dy - 1).pow(2) >= rr {
                        continue;
                    }
                    if dx * dx + dy * dy > rr {
                        let mut n = 0;
                        for a in (1..16).step_by(2) {
                            for b in (1..16).step_by(2) {
                                n += u32::from(
                                    (16 * dx - a).pow(2) + (16 * dy - b).pow(2) <= 256 * rr,
                                );
                            }
                        }
                        opacity = ((u32::from(alpha) * n + 32) / 64) as u8;
                    }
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
        if spread <= 0 {
            return;
        }
        let radius = radius.min(r.w / 2).min(r.h / 2).max(0);
        let cy = r.y + spread / 3;
        let clip = self.visible(Rect::new(r.x, cy, r.w, r.h).pad(spread));
        // One pass over the penumbra with tabulated Gaussian falloff.
        for y in clip.y..clip.bottom() {
            let dy = (cy + radius - y).max(y - (cy + r.h - 1 - radius)).max(0);
            let mut x = clip.x;
            while x < clip.right() {
                if dy == 0 && x >= r.x && x < r.right() {
                    x = r.right();
                    continue;
                }
                let dx = (r.x + radius - x).max(x - (r.right() - 1 - radius)).max(0);
                let distance = (dx * dx + dy * dy).isqrt() - radius;
                if (0..spread).contains(&distance) {
                    self.blend(
                        x,
                        y,
                        0x050811,
                        crate::desktop::golden::PENUMBRA[(128 * distance / spread) as usize],
                    );
                }
                x += 1;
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
