use crate::graphics::canvas::Canvas;

#[derive(Clone, Copy)]
pub struct Theme {
    pub sky: u32,
    pub horizon: u32,
    pub peaks: [u32; 4],
    pub glass: u32,
    pub ink: u32,
    pub accent: u32,
    pub sun: u32,
}
pub const THEMES: [Theme; 2] = [
    Theme {
        sky: 0x376182,
        horizon: 0xe9b59a,
        peaks: [0x8c808f, 0x536b82, 0x2d5068, 0x142f46],
        glass: 0x15283e,
        ink: 0xf4f7fa,
        accent: 0x8be0d1,
        sun: 0xffe5bd,
    },
    Theme {
        sky: 0x19233d,
        horizon: 0x866b98,
        peaks: [0x635788, 0x464672, 0x323459, 0x191e39],
        glass: 0x202039,
        ink: 0xf7f2ff,
        accent: 0xd5bafa,
        sun: 0xe9dcff,
    },
];
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let channel = |s: u32| ((((a >> s) & 255) * (255 - t) + ((b >> s) & 255) * t + 127) / 255) << s;
    channel(16) | channel(8) | channel(0)
}

// Piecewise ridges with a low sun, entirely generated in framebuffer coordinates.
pub fn wallpaper(c: &mut Canvas<'_>, theme: Theme) {
    let (w, h) = (c.bounds.w, c.bounds.h);
    let profiles = [
        [54, 44, 51, 38, 49, 52, 46, 50, 36, 44, 41],
        [52, 55, 59, 50, 56, 58, 52, 55, 48, 44, 49],
        [60, 57, 63, 64, 69, 65, 60, 61, 57, 53, 50],
        [64, 70, 73, 78, 80, 77, 72, 70, 64, 60, 58],
    ];
    for x in 0..w {
        let i = (x * 10 / w) as usize;
        let f = x * 10 % w;
        let heights = profiles.map(|r| (r[i] * (w - f) + r[i + 1] * f) * h / (100 * w));
        for y in 0..h {
            let mut rgb = mix(theme.sky, theme.horizon, (y * 420 / h).min(255) as u32);
            let dx = x - w * 62 / 100;
            let dy = y - h * 37 / 100;
            if dx * dx + dy * dy < (h / 13).pow(2) {
                rgb = theme.sun
            }
            for (k, top) in heights.iter().enumerate() {
                if y >= *top {
                    rgb = mix(theme.peaks[k], theme.glass, ((y - top) * 160 / h) as u32)
                }
            }
            c.pixel(x, y, rgb)
        }
    }
    c.cache_background();
    c.soften_background(super::dock::area(c.bounds));
    c.soften_background(crate::graphics::canvas::Rect::new(0, 0, w, 32));
}
