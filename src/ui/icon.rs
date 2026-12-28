use crate::{
    desktop::window_manager::App,
    graphics::canvas::{Canvas, Rect},
};

pub fn logo(c: &mut Canvas<'_>, x: i32, y: i32, ink: u32) {
    for (dx, dy, w) in [(0, 0, 12), (5, 8, 13), (0, 16, 12)] {
        c.round(Rect::new(x + dx, y + dy, w, 4), 2, ink, 255);
    }
    c.fill(Rect::new(x, y + 2, 3, 16), ink);
    c.line((x + 12, y + 1), (x + 17, y + 9), ink);
    c.line((x + 17, y + 9), (x + 12, y + 18), ink);
}
pub fn icon(c: &mut Canvas<'_>, app: App, r: Rect) {
    let white = 0xf4f8ff;
    let tint = match app {
        App::Terminal => 0x233750,
        App::About => 0x417f86,
        App::Info => 0x546fa6,
        App::Settings => 0x776591,
    };
    c.round(r, r.w / 4, tint, 255);
    c.round(
        Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h / 2),
        r.w / 5,
        white,
        20,
    );
    let x = r.x + r.w / 2;
    let y = r.y + r.h / 2;
    let a = r.w / 4;
    match app {
        App::Terminal => {
            for i in 0..3 {
                c.line((x - a + i, y - a / 2), (x - a / 3 + i, y), white);
                c.line((x - a / 3 + i, y), (x - a + i, y + a / 2), white);
            }
            c.fill(Rect::new(x + 1, y + a / 2, a, 3), white);
        }
        App::About => logo(c, x - 9, y - 10, white),
        App::Info => {
            for i in 0..3 {
                let h = a * (i + 2) / 3;
                c.round(
                    Rect::new(x - a + i * a * 3 / 4, y + a - h, a / 2, h),
                    2,
                    white,
                    255,
                );
            }
        }
        App::Settings => {
            for i in -1..=1 {
                let yy = y + i * a * 3 / 4;
                c.fill(Rect::new(x - a, yy, 2 * a, 2), white);
                c.round(Rect::new(x + i * a / 2 - 3, yy - 2, 6, 6), 2, white, 255);
            }
        }
    }
}
