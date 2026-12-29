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

const ATLAS: &[u8; 281600] = include_bytes!("../../build/icons.rgba");

fn sample(base: usize, x: usize, y: usize) -> u32 {
    let start = base + 4 * (y * 80 + x);
    let p = &ATLAS[start..start + 4];
    u32::from_be_bytes([p[3], p[0], p[1], p[2]])
}

// Filter at pixel centers so small scale changes don't make thin details jump.
pub fn icon(c: &mut Canvas<'_>, app: App, r: Rect) {
    use crate::graphics::color::mix;
    let visible = c.visible(Rect::new(r.x - 5, r.y - 5, r.w + 10, r.h + 11));
    if r.w <= 0 || r.h <= 0 || visible.w == 0 || visible.h == 0 {
        return;
    }
    let base = match app {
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
    } * 80
        * 80
        * 4;
    c.shadow(r, r.w / 4, 4);
    let uv = |p: i32, size: i32| {
        let v = (((2 * p + 1) * 80 * 128 / size) - 128).clamp(0, 79 * 256);
        ((v >> 8) as usize, (v & 255) as u8)
    };
    for y in 0..r.h {
        let (v, fy) = uv(y, r.h);
        for x in 0..r.w {
            let (u, fx) = uv(x, r.w);
            let row = |j| mix(sample(base, u, j), sample(base, (u + 1).min(79), j), fx);
            let pixel = mix(row(v), row((v + 1).min(79)), fy);
            c.blend(r.x + x, r.y + y, pixel & 0xffffff, (pixel >> 24) as u8);
        }
    }
}
