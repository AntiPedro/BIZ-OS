use crate::{
    desktop::window_manager::App,
    graphics::canvas::{Canvas, Rect},
};

pub fn logo(c: &mut Canvas<'_>, x: i32, y: i32, ink: u32) {
    for (a, b) in [
        ((2, 1), (2, 15)),
        ((2, 1), (10, 1)),
        ((10, 1), (14, 5)),
        ((14, 5), (10, 8)),
        ((6, 8), (11, 8)),
        ((11, 8), (15, 12)),
        ((15, 12), (11, 15)),
        ((11, 15), (2, 15)),
    ] {
        c.stroke((x + a.0, y + a.1), (x + b.0, y + b.1), 2, ink);
    }
}

const ATLAS: &[u8; 20 * 128 * 128 * 4] = include_bytes!("../../build/icons.rgba");

fn sample(base: usize, x: usize, y: usize) -> u32 {
    let start = base + 4 * (y * 128 + x);
    let p = &ATLAS[start..start + 4];
    u32::from_be_bytes([p[3], p[0], p[1], p[2]])
}

// Filter at pixel centers so small scale changes don't make thin details jump.
pub fn icon(c: &mut Canvas<'_>, app: App, r: Rect) {
    let visible = c.visible(Rect::new(r.x - 5, r.y - 5, r.w + 10, r.h + 11));
    if r.w <= 0 || r.h <= 0 || visible.w == 0 || visible.h == 0 {
        return;
    }
    let index = match app {
        App::Terminal => 0,
        App::About => 1,
        App::Info => 2,
        App::Settings => 3,
        App::Folders => 4,
        App::Launcher => 5,
        App::Clock => 6,
        App::Photos => 7,
        App::Files => 8,
        App::Text => 9,
        App::Tasks => 10,
        App::Web => 15,
        App::Tool(n) if n >= 5 => {
            crate::desktop::utility_icon(c, n, r);
            return;
        }
        App::Tool(n) => {
            if n < 4 {
                16 + n
            } else {
                7
            }
        }
    };
    paint(c, index, r);
}
pub fn document(c: &mut Canvas<'_>, app: App, r: Rect) {
    match app {
        App::Text => paint(c, 11, r),
        App::Launcher => paint(c, 12, r),
        _ => icon(c, app, r),
    }
}
pub fn trash(c: &mut Canvas<'_>, full: bool, r: Rect) {
    paint(c, 13 + usize::from(full), r)
}
pub(crate) fn paint(c: &mut Canvas<'_>, index: usize, r: Rect) {
    use crate::graphics::color::mix;
    let visible = c.visible(r);
    if visible.w == 0 || visible.h == 0 {
        return;
    }
    let base = index * 128 * 128 * 4;
    // The atlas contains a shadow derived from the actual silhouette.
    // Size-specific Lanczos layers are generated once in CI.
    // Match every normal Dock size at native resolution, including odd steps.
    const SIZES: [usize; 56] = [
        18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40,
        41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
        64, 66, 68, 70, 72, 76, 80, 90, 96, 116,
    ];
    const STRIDE: usize = {
        let mut i = 0;
        let mut pixels = 0;
        while i < SIZES.len() {
            pixels += SIZES[i] * SIZES[i];
            i += 1;
        }
        pixels
    };
    static CACHE: &[u8; STRIDE * 20 * 4] = include_bytes!("../../build/icon-cache.rgba");
    if r.w == r.h {
        let mut offset = index * STRIDE;
        for side in SIZES {
            if c.hd && side == r.w as usize * 2 {
                for y in visible.y..visible.bottom() {
                    for x in visible.x..visible.right() {
                        let start = offset + 2 * ((y - r.y) as usize * side + (x - r.x) as usize);
                        let pixels = [0, 1, side, side + 1].map(|d| {
                            let j = 4 * (start + d);
                            let p = &CACHE[j..j + 4];
                            (u32::from_be_bytes([0, p[0], p[1], p[2]]), p[3])
                        });
                        c.detail_rgba(x, y, pixels);
                    }
                }
                return;
            }
            if side == r.w as usize && (!c.hd || !SIZES.contains(&(side * 2))) {
                for y in visible.y..visible.bottom() {
                    for x in visible.x..visible.right() {
                        let i = 4 * (offset + (y - r.y) as usize * side + (x - r.x) as usize);
                        let p = &CACHE[i..i + 4];
                        c.blend(x, y, u32::from_be_bytes([0, p[0], p[1], p[2]]), p[3]);
                    }
                }
                return;
            }
            offset += side * side;
        }
    }
    let uv = |p: i32, size: i32| {
        let v = (((2 * p + 1) * 128 * 128 / size) - 128).clamp(0, 127 * 256);
        ((v >> 8) as usize, (v & 255) as u8)
    };
    for y in visible.y - r.y..visible.bottom() - r.y {
        let (v, fy) = uv(y, r.h);
        for x in visible.x - r.x..visible.right() - r.x {
            let (u, fx) = uv(x, r.w);
            let row = |j| mix(sample(base, u, j), sample(base, (u + 1).min(127), j), fx);
            let pixel = mix(row(v), row((v + 1).min(127)), fy);
            // Interpolate premultiplied channels so transparent borders carry no dark fringe.
            let a = pixel >> 24;
            if let Some(alpha) = core::num::NonZeroU32::new(a) {
                let channel =
                    |shift: u32| (((pixel >> shift) & 255) * 255 / alpha).min(255) << shift;
                c.blend(
                    r.x + x,
                    r.y + y,
                    channel(16) | channel(8) | channel(0),
                    a as u8,
                );
            }
        }
    }
}
