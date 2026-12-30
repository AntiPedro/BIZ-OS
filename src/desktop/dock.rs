use super::{
    theme::Theme,
    window_manager::{App, Manager},
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    ui::{icon::icon, label::center},
};

const APPS: [App; 12] = [
    App::Folders,
    App::Launcher,
    App::Terminal,
    App::Clock,
    App::Photos,
    App::Info,
    App::Settings,
    App::About,
    App::Files,
    App::Text,
    App::Tasks,
    App::Web,
];
#[derive(Default)]
pub struct Dock {
    order: Option<alloc::vec::Vec<App>>,
    pub size: i32,
    pub position: usize,
    pub auto: bool,
    pub hidden: bool,
    pub still: bool,
    press: Option<(App, i32, i32)>,
    moving: bool,
    growth: [i32; super::window_manager::APPS.len() + super::tools::NAMES.len()],
    motion: [Spring; super::window_manager::APPS.len() + super::tools::NAMES.len()],
    background: usize,
    pub full_bin: bool,
    pub(super) guest: bool,
    last_hover: Option<App>,
    last: u64,
    bounce: Option<(App, u64)>,
}

// Sample the supplied critical response from the current size on reversal.
#[derive(Default)]
struct Spring {
    start: i32,
    position: i32,
    target: i32,
    age: usize,
}
impl Spring {
    fn advance(&mut self, target: i32, elapsed: u64) -> i32 {
        if self.target != target {
            self.start = self.position;
            self.target = target;
            self.age = 0;
        }
        self.age = (self.age + elapsed as usize).min(40);
        let weight = super::golden::SPRING[self.age];
        self.position = (self.start * (4096 - weight) + target * weight + 2048) / 4096;
        self.position
    }
}

// Golden Gate / liquid proportions, in logical pixels. Use the same
// geometry for painting, pointer selection, dragging and damage tracking.
fn metric(step: i32, field: usize) -> i32 {
    i32::from(super::golden::METRICS[step.clamp(0, 160) as usize][field])
}
fn tile(s: i32) -> i32 {
    metric(s, 0)
}
fn inset(s: i32) -> i32 {
    metric(s, 3)
}
fn separator(s: i32) -> i32 {
    metric(s, 5)
}
fn tray(b: Rect, s: i32, count: i32) -> Rect {
    let h = tile(s) + metric(s, 1) + metric(s, 2);
    let w = s * count + 2 * inset(s) + separator(s);
    Rect::new((b.w - w) / 2, b.h - h - metric(s, 4), w, h)
}
pub fn step(b: Rect) -> i32 {
    super::golden::STEP.min((b.w - 16) / 13)
}
pub fn area(b: Rect) -> Rect {
    let s = step(b);
    tray(b, s, APPS.len() as i32 + 1)
}
impl Dock {
    fn list(&self) -> &[App] {
        self.order.as_deref().unwrap_or(&APPS)
    }
    pub fn sync_tools(&mut self, wm: &Manager) -> bool {
        let mut changed = false;
        for i in 0..super::tools::NAMES.len() {
            let app = App::Tool(i);
            if self.pinned(app) != wm.open(app) {
                self.toggle(app);
                changed = true;
            }
        }
        if changed {
            self.cancel_press();
        }
        changed
    }
    pub fn cancel_press(&mut self) {
        self.press = None;
        self.moving = false;
    }
    pub fn busy(&self) -> bool {
        self.press.is_some()
    }
    pub fn pinned(&self, a: App) -> bool {
        self.list().contains(&a)
    }
    pub fn toggle(&mut self, a: App) {
        let list = self.order.get_or_insert_with(|| APPS.to_vec());
        if list.contains(&a) {
            list.retain(|v| *v != a);
        } else {
            list.push(a);
        }
        self.growth.fill(0);
        self.motion = Default::default();
    }
    fn step(&self, b: Rect) -> i32 {
        (step(b) + self.size)
            .clamp(36, 68)
            .min((b.w - 16) / (self.list().len() as i32 + 2))
    }
    pub fn area(&self, b: Rect) -> Rect {
        let s = self.step(b);
        let base = tray(b, s, 1 + self.list().len() as i32);
        let w = base.w;
        let margin = ((b.w - w) / 2).clamp(0, 42);
        Rect::new(
            match self.position {
                1 => margin,
                2 => b.w - w - margin,
                _ => (b.w - w) / 2,
            },
            base.y,
            w,
            base.h,
        )
    }
    pub fn destination(&self, b: Rect, a: App) -> Rect {
        let r = self.expanded(b);
        let step = self.step(b);
        let mut x = r.x + inset(step);
        for (i, app) in self.list().iter().enumerate() {
            let w = step + self.growth[i];
            if *app == a {
                return Rect::new(x, r.bottom() - w, w, w);
            }
            x += w;
        }
        Rect::new(r.right() - step, r.y, step, step)
    }
    pub fn damage(&self, b: Rect) -> Rect {
        let r = self.expanded(b);
        // Include edge tooltips, bouncing icons and the tray shadow.
        b.intersect(Rect::new(r.x - 128, r.y - 254, r.w + 256, r.h + 274))
    }
    fn expanded(&self, b: Rect) -> Rect {
        let mut r = self.area(b);
        let extra = self.growth.iter().sum::<i32>();
        r.w += extra;
        r.x = (r.x - extra / 2).clamp(0, (b.w - r.w).max(0));
        r
    }
    pub fn trash_hit(&self, b: Rect, x: i32, y: i32) -> bool {
        let r = self.expanded(b);
        let left = r.right() - inset(self.step(b)) - self.step(b);
        !self.hidden && Rect::new(left, r.y, self.step(b), r.h).contains(x, y)
    }

    pub fn hit(&self, b: Rect, x: i32, y: i32) -> Option<App> {
        if self.hidden {
            return None;
        }
        let r = self.expanded(b);
        let mut left = r.x + inset(self.step(b));
        for (i, app) in self.list().iter().enumerate() {
            let width = self.step(b) + self.growth[i];
            if (left..left + width).contains(&x) && (r.y - self.growth[i]..r.bottom()).contains(&y)
            {
                return Some(*app);
            }
            left += width;
        }
        None
    }
    pub fn press(&mut self, app: App, x: i32, y: i32) {
        self.press = Some((app, x, y));
        self.moving = false;
    }

    // Resolve a gesture against fixed slot centres, so magnification can't
    // reorder neighbouring icons while the pointer is stationary.
    pub fn gesture(&mut self, b: Rect, p: crate::mouse::Pointer) -> Option<Option<App>> {
        let (app, x, y) = self.press?;
        self.moving |= (p.x - x).abs().max((p.y - y).abs()) > 5;
        if self.moving && (p.y - self.area(b).y).abs() < self.step(b) * 2 {
            let left = self.area(b).x;
            let step = self.step(b);
            let order = self.order.get_or_insert_with(|| APPS.to_vec());
            let dest =
                ((p.x - left - inset(step)) / step).clamp(0, order.len() as i32 - 1) as usize;
            if let Some(src) = order.iter().position(|a| *a == app) {
                if src < dest {
                    order[src..=dest].rotate_left(1)
                }
                if src > dest {
                    order[dest..=src].rotate_right(1)
                }
            }
        }
        let launch = p.buttons & 1 == 0 && !self.moving;
        if p.buttons & 1 == 0 {
            self.press = None;
            self.moving = false;
        }
        if launch {
            self.launch(app)
        }
        Some(launch.then_some(app))
    }
    fn launch(&mut self, app: App) {
        if !self.still {
            self.bounce = Some((app, crate::timer::ticks()))
        }
    }
    pub fn animate(
        &mut self,
        bounds: Rect,
        pointer_x: i32,
        hover: Option<App>,
        ticks: u64,
        period: u64,
    ) -> bool {
        if self.still && (self.bounce.is_some() || self.growth.iter().any(|&g| g != 0)) {
            self.bounce = None;
            self.motion = Default::default();
            self.growth.fill(0);
        }
        let elapsed = ticks.saturating_sub(self.last).min(12);
        if elapsed < period {
            return false;
        }
        let mut changed = self.bounce.is_some() || hover != self.last_hover;
        if !self.guest && ticks / 25 != self.last / 25 {
            let count = crate::process::snapshot()
                .iter()
                .filter(|s| s.stoppable())
                .count();
            changed |= self.background != count;
            self.background = count;
        }
        self.last = ticks;
        self.last_hover = hover;
        if self
            .bounce
            .is_some_and(|(_, start)| ticks.saturating_sub(start) >= 62)
        {
            self.bounce = None
        }
        if hover.is_none() && self.growth.iter().all(|&v| v == 0) {
            self.motion = Default::default();
            return changed;
        }
        let s = self.step(bounds);
        let first = self.area(bounds).x + inset(s) + s / 2;
        let len = self.list().len();
        for (i, g) in self.growth.iter_mut().enumerate() {
            let distance = (pointer_x - first - i as i32 * s).abs();
            let weight = if hover.is_some() && i < len && !self.still {
                super::golden::ZOOM[(distance * 64 / s).min(256) as usize]
            } else {
                0
            };
            let available = (bounds.w - s * (len as i32 + 1) - 2 * inset(s) - separator(s)).max(0);
            let amplitude = (128 - tile(s)).min(available / 3);
            let next = self.motion[i].advance((amplitude * weight + 128) / 256, elapsed);
            changed |= next != *g;
            *g = next;
        }
        changed
    }

    pub fn draw(&self, c: &mut Canvas<'_>, wm: &Manager, t: Theme, hover: Option<App>) {
        if self.hidden {
            return;
        }
        let s = self.step(c.bounds);
        let r = self.expanded(c.bounds);
        let radius = metric(s, 6);
        c.shadow(r, radius, 10);
        // Interpolate the glass crest between moving slot centres.
        c.lens(r, radius, t.glass, |x| {
            let mut prev = r.x;
            let mut height = 0;
            let mut edge = r.x + inset(s);
            for &growth in &self.growth[..self.list().len()] {
                let mid = edge + (s + growth) / 2;
                if x <= mid {
                    let u = (x - prev) * 256 / (mid - prev);
                    let blend = 256 - super::golden::CREST[u.clamp(0, 256) as usize];
                    return (height * (256 - blend) + growth * blend) / 4;
                }
                prev = mid;
                height = growth;
                edge += s + growth;
            }
            height * 64 * (r.right() - x) / (r.right() - prev)
        });
        // Stabilize contrast when the wallpaper has fine bright detail.
        c.round(
            r.pad(-1),
            radius - 1,
            if t.light() { 0xf6f6f6 } else { 0x1c1c1e },
            64,
        );
        // The original two diagonal linear gradients, sampled on the
        // framebuffer instead of Direct2D rounded rectangle strokes.
        let [ambient, key, back, _] = super::golden::RIM[usize::from(!t.light())];
        let span = (r.h * 50 + r.w * 18).max(1);
        let falloff =
            |p: i32| i32::from(super::golden::FALLOFF[(p * 10000 / span).clamp(0, 100) as usize]);
        for y in 0..r.h {
            let ends = y.min(r.h - 1 - y);
            for x in 0..if ends > 2 { radius + 2 } else { (r.w + 1) / 2 } {
                let dx = (radius - x).max(0);
                let dy = (radius - ends).max(0);
                let depth = radius - (dx * dx + dy * dy).isqrt();
                if !(1..=2).contains(&depth) {
                    continue;
                }
                for col in [x, r.w - 1 - x] {
                    let shine = (falloff(col + y) * i32::from(key)
                        + falloff(r.w + r.h - 2 - col - y) * i32::from(back))
                        / 255;
                    let alpha = if depth == 1 {
                        i32::from(ambient) + shine * 85 / 100
                    } else {
                        shine / 10
                    };
                    c.blend(r.x + col, r.y + y, 0xffffff, alpha.min(255) as u8);
                }
            }
        }
        let mut left = r.x + inset(s);
        for (i, &app) in self.list().iter().enumerate() {
            let slot = s + self.growth[i];
            let x = left + slot / 2;
            left += slot;
            let w = tile(s) + self.growth[i];
            let lift = match self.bounce {
                Some((a, start)) if a == app => {
                    let dt = self.last.saturating_sub(start).min(62) as usize;
                    tile(s) * super::golden::HOP[dt] / 512
                }
                _ => 0,
            };
            let held = self.press.is_some_and(|(a, _, _)| a == app);
            let top =
                r.bottom() - metric(s, 2) - w - lift - if held && self.moving { 9 } else { 0 };
            icon(c, app, Rect::new(x - w / 2, top, w, w));
            if app == App::Tasks && self.background > 0 {
                let badge = x + w / 2 - 3;
                c.round(Rect::new(badge - 9, top - 5, 18, 18), 9, 0x2366bb, 255);
                center(
                    c,
                    badge,
                    top - 3,
                    &alloc::format!("{}", self.background),
                    t.ink,
                    Face::Small,
                );
            }
            if held {
                c.round(Rect::new(x - w / 2, top, w, w), w / 4, 0x111117, 60);
            }
            if wm.open(app) {
                c.round(
                    Rect::new(x - 2, r.bottom() - 6, 4, 4),
                    2,
                    if wm.active() == Some(app) {
                        t.ink
                    } else {
                        t.accent
                    },
                    255,
                )
            }
            if self.press.is_none() && hover == Some(app) {
                let width = font::width(Face::Small, app.title()) + 20;
                let tip = Rect::new(
                    (x - width / 2).clamp(0, c.bounds.w - width),
                    top - 34,
                    width,
                    24,
                );
                c.shadow(tip, 8, 4);
                c.lens(tip, 8, t.glass, |_| 0);
                c.round(
                    tip,
                    8,
                    0xffffff,
                    super::golden::RIM[usize::from(!t.light())][3],
                );
                center(
                    c,
                    tip.x + width / 2,
                    tip.y + 5,
                    app.title(),
                    t.ink,
                    Face::Small,
                );
            }
        }

        c.round(
            Rect::new(left + separator(s) / 2, r.y + 9, 1, r.h - 18),
            0,
            t.ink,
            85,
        );
        let x = left + separator(s) + s / 2;
        let side = tile(s);
        crate::ui::icon::trash(
            c,
            self.full_bin,
            Rect::new(x - side / 2, r.bottom() - metric(s, 2) - side, side, side),
        );
    }
}
