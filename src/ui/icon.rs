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

pub fn icon(c: &mut Canvas<'_>, app: App, r: Rect) {
    let (top, base) = match app {
        App::Terminal => (0x586473, 0x101620),
        App::About => (0x66d3e8, 0x2758c1),
        App::Info => (0x40565e, 0x142831),
        App::Settings => (0xd9e0ec, 0x687688),
    };
    let radius = r.w * 24 / 100;
    c.shadow(r, radius, 4);
    c.round(r, radius, 0xf4fbff, 225);
    let body = Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2);
    for row in 0..body.h {
        let color = crate::desktop::theme::mix(top, base, (row * 255 / body.h) as u32);
        c.clipped(Rect::new(body.x, body.y + row, body.w, 1), |c| {
            c.round(body, radius - 1, color, 255)
        });
    }
    let x = r.x + r.w / 2;
    let y = r.y + r.h / 2;
    let u = r.w / 4;
    let weight = (r.w / 16).max(2);
    let white = 0xfafbff;
    match app {
        App::Terminal => {
            c.stroke((x - u, y - u / 2), (x - u / 3, y), weight, white);
            c.stroke((x - u / 3, y), (x - u, y + u / 2), weight, white);
            c.stroke((x, y + u / 2), (x + u, y + u / 2), weight, white);
        }
        App::About => logo(c, x - 8, y - 8, white),
        App::Info => {
            for (i, col) in [0x79d8ff, 0x73edc2, 0xffbc72].into_iter().enumerate() {
                let xx = x - u + i as i32 * u;
                c.stroke((xx, y + u - 2), (xx, y - i as i32 * u / 2), weight + 2, col);
            }
        }
        App::Settings => {
            for (i, off) in [-1, 1, 0].into_iter().enumerate() {
                let yy = y + (i as i32 - 1) * u * 3 / 4;
                c.stroke((x - u, yy), (x + u, yy), weight, 0x354255);
                let xx = x + off * u / 2;
                c.round(Rect::new(xx - 4, yy - 3, 8, 8), 4, 0x3c4756, 160);
                c.round(Rect::new(xx - 3, yy - 3, 6, 6), 3, white, 255);
            }
        }
    }
}
