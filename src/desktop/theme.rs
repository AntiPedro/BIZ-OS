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
    let (w, h) = (c.bounds.w, c.bounds.h);
    if t.photo {
        let scale = (1672 * 1024 / w).min(941 * 1024 / h);
        let offset = (1672 * 1024 - w * scale) / 2;
        for y in 0..h {
            let row = (y * scale / 1024) * 1672;
            for x in 0..w {
                let col = (offset + x * scale) / 1024;
                c.pixel(x, y, photo((row + col) as usize));
            }
        }
    } else {
        panorama(c, t);
    }
    c.cache_background();
    c.soften_background(Rect::new(0, 0, w, 26));
}

pub fn photo(pixel: usize) -> u32 {
    static RGB: &[u8; 1672 * 941 * 3] = include_bytes!("../../build/strait.rgb");
    let i = pixel * 3;
    u32::from_be_bytes([0, RGB[i], RGB[i + 1], RGB[i + 2]])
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
