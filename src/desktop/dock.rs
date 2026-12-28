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
    (b.w / 18).clamp(46, 54)
}
pub fn area(b: Rect) -> Rect {
    let s = step(b);
    let w = s * APPS.len() as i32 + 16;
    Rect::new((b.w - w) / 2, b.h - s - 15, w, s + 11)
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
    pub fn animate(
        &mut self,
        bounds: Rect,
        pointer_x: i32,
        hover: Option<App>,
        ticks: u64,
    ) -> bool {
        if ticks - self.last < 2 {
            return false;
        }
        self.last = ticks;
        let mut changed = self.bounce.is_some();
        if self.bounce.is_some_and(|(_, start)| ticks - start >= 32) {
            self.bounce = None
        }
        let s = step(bounds);
        let first = area(bounds).x + 8 + s / 2;
        for (i, g) in self.growth.iter_mut().enumerate() {
            // A continuous bell around the pointer avoids a size jump at cell edges.
            let target = if hover.is_some() {
                let distance = (pointer_x - first - i as i32 * s).abs().min(2 * s);
                let u = distance * 256 / (2 * s);
                let falloff = 256 - u * u / 256;
                (21 * falloff * falloff * falloff + (1 << 23)) >> 24
            } else {
                0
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
        c.shadow(r, 16, 6);
        c.glass(r, 16, t.glass);
        let mut left = r.x + 8;
        for (i, &app) in APPS.iter().enumerate() {
            let slot = s + self.growth[i];
            let x = left + slot / 2;
            left += slot;
            let w = slot - 13;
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
                c.round(tip, 8, t.ink, 105);
                c.round(
                    Rect::new(tip.x + 1, tip.y + 1, tip.w - 2, tip.h - 2),
                    7,
                    t.glass,
                    220,
                );
                center(c, x, tip.y + 5, app.title(), t.ink, Face::Small);
            }
        }
    }
}
