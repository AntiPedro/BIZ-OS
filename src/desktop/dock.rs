use super::{
    theme::Theme,
    window_manager::{App, Manager, APPS},
};
use crate::{
    graphics::canvas::{Canvas, Rect},
    ui::{icon::icon, label::label},
};
#[derive(Default)]
pub struct Dock {
    size: [i32; APPS.len()],
    last: u64,
}
pub fn step(b: Rect) -> i32 {
    (b.w / 14).clamp(52, 76)
}
pub fn area(b: Rect) -> Rect {
    let s = step(b);
    let w = s * APPS.len() as i32 + 20;
    Rect::new((b.w - w) / 2, b.h - s - 22, w, s + 10)
}
pub fn hit(b: Rect, x: i32, y: i32) -> Option<App> {
    let r = area(b);
    if !r.contains(x, y) || x < r.x + 10 {
        return None;
    }
    APPS.get(((x - r.x - 10) / step(b)) as usize).copied()
}
impl Dock {
    pub fn animate(&mut self, hover: Option<App>, ticks: u64) -> bool {
        if ticks - self.last < 2 {
            return false;
        }
        self.last = ticks;
        let mut changed = false;
        for (i, app) in APPS.iter().enumerate() {
            let target = if Some(*app) == hover { 12 } else { 0 };
            let d = (target - self.size[i]).clamp(-3, 3);
            self.size[i] += d;
            changed |= d != 0;
        }
        changed
    }
    pub fn draw(&self, c: &mut Canvas<'_>, wm: &Manager, t: Theme, hover: Option<App>) {
        let r = area(c.bounds);
        let s = step(c.bounds);
        c.round(r, 20, t.ink, 100);
        c.round(
            Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2),
            19,
            t.glass,
            145,
        );
        for (i, app) in APPS.iter().enumerate() {
            let x = r.x + 10 + s * i as i32 + s / 2;
            let w = s - 14 + self.size[i];
            icon(c, *app, Rect::new(x - w / 2, r.bottom() - 15 - w, w, w));
            if wm.open(*app) {
                c.round(
                    Rect::new(x - 3, r.bottom() - 10, 6, 5),
                    2,
                    if wm.active() == Some(*app) {
                        t.accent
                    } else {
                        t.ink
                    },
                    255,
                )
            }
            if hover == Some(*app) {
                let width = app.title().chars().count() as i32 * 8 + 24;
                c.round(
                    Rect::new(x - width / 2, r.y - 39, width, 27),
                    8,
                    t.glass,
                    230,
                );
                label(c, x - width / 2 + 12, r.y - 33, app.title(), t.ink);
            }
        }
    }
}
