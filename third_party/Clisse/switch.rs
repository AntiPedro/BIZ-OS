//! `src/switch.tsx`: the switch's springs and gestures.
use crate::press::Rect;
use crate::spring::Spring;

/// `--lg-scale`.
pub const SCALE: f64 = 26.0 / 67.0;
pub const TRAVEL: f64 = 57.9 * SCALE;
pub const WIDTH: f64 = 160.0 * SCALE;
pub const HEIGHT: f64 = 26.0;
/// `hold.ts`: how long a touch rests before it belongs to the control.
pub const HOLD: f64 = 0.150;

#[derive(Clone, Copy, Debug)]
struct Gesture {
    x: f64,
    y: f64,
    from: f64,
    moved: bool,
    at: f64,
    rect: Rect,
}

#[derive(Clone, Copy, Debug)]
pub struct Switch {
    checked: bool,
    /// Controlled: a change is only reported, and `set_checked` applies it.
    pub controlled: bool,
    pub disabled: bool,
    pub reduced_motion: bool,
    position: Spring,
    color: Spring,
    lift: Spring,
    gesture: Option<Gesture>,
}

impl Switch {
    pub fn new(checked: bool) -> Self {
        let v = if checked { 1.0 } else { 0.0 };
        Switch {
            checked,
            controlled: false,
            disabled: false,
            reduced_motion: false,
            position: Spring::new(v, (1000.0, 80.0)),
            color: Spring::new(v, (1000.0, 80.0)),
            lift: Spring::new(0.0, (2000.0, 80.0)),
            gesture: None,
        }
    }

    pub fn checked(&self) -> bool {
        self.checked
    }
    pub fn held(&self) -> bool {
        self.gesture.is_some()
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
        self.sync();
    }

    fn sync(&mut self) {
        let v = if self.checked { 1.0 } else { 0.0 };
        self.position.go(v, self.reduced_motion);
        self.color.go(v, self.reduced_motion);
    }

    fn change(&mut self, next: bool) -> Option<bool> {
        if !self.controlled {
            self.checked = next;
        }
        self.sync();
        Some(next)
    }

    fn settle(&mut self, next: Option<bool>) -> Option<bool> {
        self.gesture = None;
        self.lift.go(0.0, self.reduced_motion);
        match next {
            Some(next) if next != self.checked => self.change(next),
            _ => {
                self.sync();
                None
            }
        }
    }

    pub fn pointer_down(&mut self, x: f64, y: f64, rect: Rect, now: f64) {
        if self.disabled || self.gesture.is_some() {
            return;
        }
        let from = if self.checked { 1.0 } else { 0.0 };
        self.gesture = Some(Gesture {
            x,
            y,
            from,
            moved: false,
            at: now,
            rect,
        });
        self.lift.go(1.0, self.reduced_motion);
    }

    pub fn pointer_move(&mut self, x: f64, y: f64, now: f64) {
        let Some(g) = self.gesture else { return };
        let dx = x - g.x;
        let dy = (y - g.y).abs();
        let held = g.moved || now - g.at >= HOLD;
        if !held && dy > 10.0 && dy > dx.abs() + 4.0 {
            self.settle(None);
            return;
        }
        if !g.moved && dx.abs() < 4.0 {
            return;
        }
        self.gesture = Some(Gesture { moved: true, ..g });
        let value = g.from + dx / TRAVEL;
        let overshoot = if value < 0.0 {
            value
        } else if value > 1.0 {
            value - 1.0
        } else {
            0.0
        };
        self.position.go(
            value.clamp(0.0, 1.0) + overshoot / 22.0,
            self.reduced_motion,
        );
        self.color
            .go(if value > 0.5 { 1.0 } else { 0.0 }, self.reduced_motion);
    }

    /// Returns the new state if letting go changed it.
    pub fn pointer_up(&mut self, x: f64, y: f64) -> Option<bool> {
        let g = self.gesture?;
        let value = g.from + (x - g.x) / TRAVEL;
        let near = y >= g.rect.y - 24.0 && y <= g.rect.y + g.rect.h + 24.0;
        let next = if g.moved {
            Some(value > 0.5)
        } else if near {
            Some(!self.checked)
        } else {
            None
        };
        self.settle(next)
    }

    pub fn cancel(&mut self) {
        if self.gesture.is_some() {
            self.settle(None);
        }
    }

    /// A click that no gesture made: the keyboard, or an assistive technology.
    pub fn click(&mut self) -> Option<bool> {
        if self.disabled {
            return None;
        }
        self.change(!self.checked)
    }

    pub fn step(&mut self, dt: f64) -> bool {
        let a = self.position.step(dt);
        let b = self.color.step(dt);
        let c = self.lift.step(dt);
        a | b | c
    }

    /// The thumb's offset along the track, in px.
    pub fn thumb_x(&self) -> f64 {
        self.position.value() * TRAVEL
    }
    pub fn thumb_scale(&self) -> f64 {
        0.65 + 0.25 * self.lift.value()
    }
    pub fn fill_opacity(&self) -> f64 {
        self.color.value().clamp(0.0, 1.0)
    }
    /// `--lg-lift`.
    pub fn lifted(&self) -> f64 {
        self.lift.value().clamp(0.0, 1.0)
    }
    pub fn face_opacity(&self) -> f64 {
        1.0 - 0.85 * self.lifted()
    }
    pub fn lens_active(&self) -> bool {
        self.lift.value() > 0.01
    }

    /// The thumb's unscaled box, within the switch's box `at`.
    pub fn thumb_layout(at: Rect) -> Rect {
        let (w, h) = (146.0 * SCALE, 92.0 * SCALE);
        Rect::new(at.x - 21.95 * SCALE, at.y + (at.h - h) / 2.0, w, h)
    }

    /// The thumb as it's drawn: moved and scaled.
    pub fn thumb(&self, at: Rect) -> Rect {
        let s = self.thumb_scale();
        Switch::thumb_layout(at).transformed(s, s, self.thumb_x(), 0.0)
    }

    /// The squished copy of the track seen through the lifted thumb.
    pub fn inset_track(&self, at: Rect) -> Rect {
        let l = self.lifted();
        let w = at.w * (0.85 + 0.1 * l);
        let h = at.h * 0.75 * (0.525 + 0.45 * l);
        let (cx, cy) = at.center();
        Rect::new(cx - w / 2.0, cy - h / 2.0, w, h)
    }
}
