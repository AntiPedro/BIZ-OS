use super::{
    theme::Theme,
    window_manager::{App, Manager, APPS},
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    ui::{icon::icon, label::center},
};

#[derive(Default)]
pub struct Dock {
    growth: [i32; APPS.len()],
    last: u64,
    bounce: Option<(App, u64)>,
}

pub fn step(b: Rect) -> i32 {
    (b.w / 18).clamp(46, 56)
}
pub fn area(b: Rect) -> Rect {
    let s = step(b);
    let w = s * APPS.len() as i32 + 16;
    Rect::new((b.w - w) / 2, b.h - s - 16, w, s + 10)
}
impl Dock {
    pub fn hit(&self, b: Rect, x: i32, y: i32) -> Option<App> {
        let r = area(b);
        let mut left = r.x + 8 - self.growth.iter().sum::<i32>() / 2;
        for (i, app) in APPS.iter().enumerate() {
            let width = step(b) + self.growth[i];
            if (left..left + width).contains(&x) && (r.y - self.growth[i]..r.bottom()).contains(&y)
            {
                return Some(*app);
            }
            left += width;
        }
        None
    }
    pub fn launch(&mut self, app: App) {
        self.bounce = Some((app, crate::timer::ticks()))
    }
    pub fn animate(&mut self, hover: Option<App>, ticks: u64) -> bool {
        if ticks - self.last < 2 {
            return false;
        }
        self.last = ticks;
        let mut changed = self.bounce.is_some();
        if self.bounce.is_some_and(|(_, start)| ticks - start >= 32) {
            self.bounce = None
        }
        let focus = APPS.iter().position(|a| Some(*a) == hover);
        for (i, g) in self.growth.iter_mut().enumerate() {
            let target = match focus.map(|j| j.abs_diff(i)) {
                Some(0) => 20,
                Some(1) => 7,
                _ => 0,
            };
            let distance = target - *g;
            if distance != 0 {
                *g += distance.signum() * ((distance.abs() + 2) / 3);
                changed = true;
            }
        }
        changed
    }

    pub fn draw(&self, c: &mut Canvas<'_>, wm: &Manager, t: Theme, hover: Option<App>) {
        let s = step(c.bounds);
        let mut r = area(c.bounds);
        let extra = self.growth.iter().sum::<i32>();
        r.x -= extra / 2;
        r.w += extra;
        c.shadow(r, 18, 6);
        c.round(r, 18, 0xffffff, 110);
        c.round(
            Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2),
            17,
            t.glass,
            135,
        );
        c.clipped(Rect::new(r.x, r.y, r.w, 3), |c| {
            c.round(r, 18, 0xffffff, 65)
        });
        let mut left = r.x + 8;
        for (i, &app) in APPS.iter().enumerate() {
            let slot = s + self.growth[i];
            let x = left + slot / 2;
            left += slot;
            let w = slot - 8;
            let lift = match self.bounce {
                Some((a, start)) if a == app => {
                    let dt = self.last.saturating_sub(start).min(32) as i32;
                    dt * (32 - dt) / 18
                }
                _ => 0,
            };
            let top = r.bottom() - 12 - w - lift;
            icon(c, app, Rect::new(x - w / 2, top, w, w));
            if wm.open(app) {
                c.round(
                    Rect::new(x - 2, r.bottom() - 8, 4, 4),
                    2,
                    if wm.active() == Some(app) {
                        t.ink
                    } else {
                        t.accent
                    },
                    255,
                )
            }
            if hover == Some(app) {
                let width = font::width(Face::Small, app.title()) + 20;
                let tip = Rect::new(x - width / 2, top - 34, width, 24);
                c.shadow(tip, 8, 4);
                c.round(tip, 8, t.glass, 232);
                center(c, x, tip.y + 5, app.title(), t.ink, Face::Small);
            }
        }
    }
}
