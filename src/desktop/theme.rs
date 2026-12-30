use crate::graphics::canvas::{Canvas, Rect};
#[derive(Clone, Copy)]
pub struct Theme {
    photo: bool,
    pub sky: u32,
    pub horizon: u32,
    pub sea: u32,
    pub hills: [u32; 3],
    pub glass: u32,
    pub ink: u32,
    pub accent: u32,
    pub sun: u32,
}
impl Theme {
    pub fn light(self) -> bool {
        self.ink < 0x808080
    }
}
pub const THEMES: [Theme; 2] = [
    Theme {
        photo: true,
        sky: 0x677c9a,
        horizon: 0xf8b86e,
        sea: 0x223954,
        hills: [0xab7562, 0x6c5260, 0x302e40],
        glass: 0x202126,
        ink: 0xfafaff,
        accent: 0x83beff,
        sun: 0xffefbf,
    },
    Theme {
        photo: false,
        sky: 0x111c38,
        horizon: 0x967897,
        sea: 0x0a1b32,
        hills: [0x575475, 0x393c5b, 0x191f38],
        glass: 0x1d202c,
        ink: 0xf7f7ff,
        accent: 0xb5affe,
        sun: 0xe7ecff,
    },
];
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    crate::graphics::color::mix(a, b, t.min(255) as u8)
}
fn noise(x: i32, y: i32) -> i32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0x85ebca77);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    ((n ^ (n >> 15)) & 255) as i32
}
fn ridge(x: i32, k: i32) -> i32 {
    let mut h = 0;
    for s in [128, 64, 32, 16, 8, 4] {
        let i = x / s;
        let t = x % s;
        h += (noise(i, k) * (s - t) + noise(i + 1, k) * t) / 420;
    }
    h
}

// Cache the selected scene once per theme change.
pub fn wallpaper(c: &mut Canvas<'_>, t: Theme) {
    let w = c.bounds.w;
    if t.photo {
        picture(c, c.bounds);
    } else {
        panorama(c, t);
    }
    c.cache_background();
    c.soften_background(Rect::new(0, 0, w, super::menu_bar::HEIGHT));
}

// Fixed point horizontal taps for common photo draws. Each boot
// worker initializes different columns. Missing entries fall back to math.
use core::sync::atomic::{AtomicU32, Ordering};
static TAPS: [AtomicU32; 4096] = [const { AtomicU32::new(0) }; 4096];
static SIZE: AtomicU32 = AtomicU32::new(0);
pub(crate) fn prepare_photo(lane: usize, stride: usize, width: usize, height: usize) {
    if width == 0 || width > 4096 || height == 0 || height > 4096 {
        return;
    }
    let scale = (3840 * 65536 / width).min(2160 * 65536 / height);
    for x in (lane..width).step_by(stride) {
        let q = ((3840 * 65536 - width * scale + (2 * x + 1) * scale) / 2)
            .saturating_sub(32768)
            .min(3839 * 65536);
        TAPS[x].store(q as u32 + 1, Ordering::Release);
    }
    SIZE.store((width * 65536 + height) as u32, Ordering::Release);
}
static RGB: &[u8; 3840 * 2160 * 3] = include_bytes!("../../build/bridge.rgb");
// Additional CPUs claim independent scanline blocks while the bootstrap CPU
// initializes memory. The high byte marks a complete pixel, including black.
// Acquire/release publication avoids sharing mutable Canvas state across CPUs.
static PHOTO: [AtomicU32; 1920 * 1080] = [const { AtomicU32::new(0) }; 1920 * 1080];
static NEXT_ROW: AtomicU32 = AtomicU32::new(0);
pub(crate) fn photo_jobs(width: usize, height: usize) {
    if width == 0 || height == 0 || width > 1920 || height > 1080 {
        return;
    }
    let scale = (3840 * 65536 / width).min(2160 * 65536 / height);
    let axis = |p: usize, n: usize, len: usize| {
        let q = ((n * 65536 - len * scale + (2 * p + 1) * scale) / 2)
            .saturating_sub(32768)
            .min((n - 1) * 65536);
        (q >> 16, ((q >> 16) + 1).min(n - 1), (q >> 8) as u8)
    };
    let at = |x: usize, y: usize| {
        let i = (y * 3840 + x) * 3;
        u32::from_be_bytes([0, RGB[i], RGB[i + 1], RGB[i + 2]])
    };
    let blend = crate::graphics::color::mix;
    loop {
        let first = NEXT_ROW.fetch_add(8, Ordering::Relaxed) as usize;
        if first >= height {
            return;
        }
        for y in first..(first + 8).min(height) {
            let (a, b, fy) = axis(y, 2160, height);
            for x in 0..width {
                let (u, v, fx) = axis(x, 3840, width);
                let row = |j| blend(at(u, j), at(v, j), fx);
                PHOTO[y * width + x]
                    .store(0xff000000 | blend(row(a), row(b), fy), Ordering::Release);
            }
        }
    }
}
pub fn picture(c: &mut Canvas<'_>, dest: Rect) {
    if dest.w <= 320 && dest.h <= 180 {
        cover(
            c,
            dest,
            320,
            180,
            include_bytes!("../../build/bridge-small.rgb"),
        );
    } else {
        cover(c, dest, 3840, 2160, RGB);
    }
}
// Fixed-point, center-cropped sampling shared by wallpaper, Photos and VFS previews.
pub fn cover(c: &mut Canvas<'_>, dest: Rect, w: usize, h: usize, data: &[u8]) {
    if dest.w <= 0 || dest.h <= 0 || w == 0 || h == 0 || data.len() != w * h * 3 {
        return;
    }
    let scale = (w * 65536 / dest.w as usize).min(h * 65536 / dest.h as usize);
    let axis = |p: i32, n: usize, len: i32| {
        let q = ((n * 65536 - len as usize * scale + (2 * p as usize + 1) * scale) / 2)
            .saturating_sub(32768)
            .min((n - 1) * 65536);
        (q >> 16, ((q >> 16) + 1).min(n - 1), (q >> 8) as u8)
    };
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 3;
        u32::from_be_bytes([0, data[i], data[i + 1], data[i + 2]])
    };
    let r = c.visible(dest);
    let cached = w == 3840
        && h == 2160
        && dest.w <= 4096
        && dest.h <= 4096
        && SIZE.load(Ordering::Acquire) == (dest.w * 65536 + dest.h) as u32;
    let photo = cached
        && dest.w <= 1920
        && dest.h <= 1080
        && NEXT_ROW.load(Ordering::Relaxed) != 0
        && core::ptr::eq(data.as_ptr(), RGB.as_ptr());
    let blend = crate::graphics::color::mix;
    for y in r.y..r.bottom() {
        let (a, b, fy) = axis(y - dest.y, h, dest.h);
        for x in r.x..r.right() {
            let col = x - dest.x;
            if photo {
                let i = (y - dest.y) as usize * dest.w as usize + col as usize;
                let rgb = PHOTO[i].load(Ordering::Acquire);
                if rgb != 0 {
                    c.pixel(x, y, rgb & 0xffffff);
                    continue;
                }
            }
            let tap = if cached {
                TAPS[col as usize].load(Ordering::Acquire)
            } else {
                0
            };
            let (u, v, fx) = if tap == 0 {
                axis(col, w, dest.w)
            } else {
                let q = (tap - 1) as usize;
                (q >> 16, ((q >> 16) + 1).min(w - 1), (q >> 8) as u8)
            };
            let row = |j| blend(at(u, j), at(v, j), fx);
            c.pixel(x, y, blend(row(a), row(b), fy));
        }
    }
}

fn panorama(c: &mut Canvas<'_>, t: Theme) {
    let (w, h) = (c.bounds.w, c.bounds.h);
    let water = h * 59 / 100;
    let sx = w * 27 / 100;
    let sy = h * 43 / 100;
    let sun = h / 22;
    for x in 0..w {
        let dx = x - sx;
        let hills = [0, 1, 2].map(|k| {
            water
                - (ridge(x * 1280 / w, k + 8) + ((x - w / 3).abs() * 120 / w) - 48 - k * 22) * h
                    / 800
        });
        for y in 0..h {
            let mut rgb;
            if y < water {
                let v = (y * 255 / water) as u32;
                rgb = mix(t.sky, t.horizon, v);
                let dist = (dx * dx + (y - sy) * (y - sy)).isqrt();
                let glow = (220 - dist * 460 / h).max(0);
                rgb = mix(rgb, t.sun, (glow * glow / 320) as u32);
                if dist <= sun {
                    rgb = t.sun
                }
                for (k, top) in hills.iter().enumerate() {
                    if y >= *top {
                        rgb = mix(t.hills[k], t.horizon, ((y - top) * 185 / h) as u32)
                    }
                }
            } else {
                let d = y - water;
                let ripple = noise(x / (4 + d / 27), y);
                let swell = noise(x / 37, y / 2);
                let light =
                    (180 - d * 390 / h + (ripple - 128) / 5 + (swell - 128) / 7).clamp(0, 255);
                rgb = mix(t.sea, t.horizon, light as u32);
                let band = (255 - dx.abs() * 255 / (sun + d / 4)).max(0);
                rgb = mix(rgb, t.sun, (band * ripple / 240) as u32);
            }
            let grain = noise(x, y);
            c.pixel(
                x,
                y,
                mix(
                    rgb,
                    if grain > 127 { 0xffffff } else { 0 },
                    (grain % 5) as u32,
                ),
            );
        }
    }
    bridge(c, w, h, water);
}

fn bridge(c: &mut Canvas<'_>, w: i32, h: i32, water: i32) {
    let far = w * 45 / 100;
    let near = w * 79 / 100;
    let span = near - far;
    let deck = |x: i32| h * 48 / 100 - (x - far) * h / (span * 10);
    let tower = |x: i32| h / 8 + (x - far) * h / (span * 7);
    for x in far - span / 2..w {
        let z = (x - far) * 1024 / span;
        let t = if z < 0 {
            -z
        } else if z > 1024 {
            z - 1024
        } else {
            z
        };
        let progress = 4 * t * (1024 - t) / 1024;
        let floor = deck(x);
        let top = floor - tower(x) + progress * (tower(x) - h / 32) / 1024;
        let tint = mix(0x705050, 0x1e2333, ((x - far).max(0) * 220 / span) as u32);
        let thickness = (x * 7 / w).max(2);
        c.fill(Rect::new(x, floor, 1, thickness), tint);
        c.pixel(x, floor, 0xc58a65);
        c.fill(Rect::new(x, top, 1, 2), tint);
        if (x - far) % (span / 30) == 0 {
            c.round(Rect::new(x, top, 1, floor - top), 0, tint, 145);
            c.pixel(x, floor - 1, 0xffdfa3);
        }
    }
    for x in [far, near] {
        let y = deck(x) - tower(x);
        let size = if x == far { w / 110 } else { w / 66 };
        for xx in [x - size, x + size] {
            c.fill(Rect::new(xx, y, size / 2, water - y + 3), 0x302d38);
            c.fill(Rect::new(xx, y, 2, water - y), 0xad6c52);
            c.pixel(xx, y - 1, 0xff925f);
        }
        for yy in [y + 6, y + tower(x) / 3, deck(x) - 3, water - 8] {
            c.fill(Rect::new(x - size, yy, 2 * size, 3), 0x41343a);
        }
    }
}

pub fn dawn(c: &mut Canvas<'_>) {
    static HEIGHTS: &[u8; 3840 * 6 * 2] = include_bytes!("../../build/ridges.bin");
    let b = c.bounds;
    let scale = (3840 * 1024 / b.w).min(2160 * 1024 / b.h);
    let colors = [0xd78e89, 0xb56e81, 0x864f73, 0x544268, 0x34345a, 0x16253e];
    for x in 0..b.w {
        let u = 1920 + (2 * x - b.w) * scale / 2048;
        let mut heights = [0; 6];
        for (layer, v) in heights.iter_mut().enumerate() {
            let k = 2 * (layer * 3840 + u as usize);
            *v = i32::from(u16::from_le_bytes([HEIGHTS[k], HEIGHTS[k + 1]]));
        }
        for y in 0..b.h {
            let v = 1080 + (2 * y - b.h) * scale / 2048;
            let mut color = mix(0x536d9b, 0xffc69d, (v / 4) as u32);
            if (u - 2540).pow(2) + (v - 680).pow(2) < 115 * 115 {
                color = 0xffe2bc
            }
            if let Some(i) = heights.iter().rposition(|&h| h <= v) {
                color = mix(colors[i], 0x171d37, ((v - heights[i]) / 3) as u32);
            }
            c.pixel(x, y, color);
        }
    }
    c.cache_background();
    c.soften_background(Rect::new(0, 0, b.w, super::menu_bar::HEIGHT));
}
