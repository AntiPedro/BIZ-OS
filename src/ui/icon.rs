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

const ATLAS: &[u8; 15 * 128 * 128 * 4] = include_bytes!("../../build/icons.rgba");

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
        App::Web => {
            let mid = (r.x + r.w / 2, r.y + r.h / 2);
            let a = r.w / 3;
            c.round(r, r.w / 4, 0x236fa9, 255);
            for x in [-a / 2, 0, a / 2] {
                c.stroke((mid.0 + x, mid.1 - a), (mid.0 + x, mid.1 + a), 1, 0xe0f6ff);
            }
            for y in [-a / 2, 0, a / 2] {
                c.stroke((mid.0 - a, mid.1 + y), (mid.0 + a, mid.1 + y), 1, 0xe0f6ff);
            }
            c.circle(mid.0, mid.1, a as u16, 0xffffff);
            return;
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
fn paint(c: &mut Canvas<'_>, index: usize, r: Rect) {
    use crate::graphics::color::mix;
    let visible = c.visible(r);
    if visible.w == 0 || visible.h == 0 {
        return;
    }
    let base = index * 128 * 128 * 4;
    // The atlas contains a shadow derived from the actual silhouette.
    // Size-specific Lanczos layers are generated once in CI.
    const SIZES: [usize; 23] = [
        18, 21, 26, 32, 33, 34, 40, 42, 48, 52, 54, 64, 44, 46, 50, 56, 60, 72, 80, 96, 58, 90, 116,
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
    static CACHE: &[u8; STRIDE * 15 * 4] = include_bytes!("../../build/icon-cache.rgba");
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
    for y in 0..r.h {
        let (v, fy) = uv(y, r.h);
        for x in 0..r.w {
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
