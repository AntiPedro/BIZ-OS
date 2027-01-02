//! `src/slider.tsx`: a range input under a lens that lifts while held.
use crate::press::Rect;
use crate::spring::Spring;

/// The native thumb's width, which the pointer maps against.
const INPUT_THUMB: f64 = 36.0;

#[derive(Clone, Copy, Debug)]
pub struct Slider {
    value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub disabled: bool,
    pub reduced_motion: bool,
    lift: Spring,
    held: bool,
}

impl Slider {
    pub fn new(value: f64, min: f64, max: f64, step: f64) -> Self {
        let mut s = Slider {
            value: min,
            min,
            max,
            step,
            disabled: false,
            reduced_motion: false,
            lift: Spring::new(0.0, (2000.0, 80.0)),
            held: false,
        };
        s.set(value);
        s
    }

    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn held(&self) -> bool {
        self.held
    }

    /// Snapped to `step` from `min`, within the range, as a range input does.
    pub fn set(&mut self, value: f64) -> Option<f64> {
        let max = self.max.max(self.min);
        let mut v = value.clamp(self.min, max);
        if self.step > 0.0 {
            v = self.min + ((v - self.min) / self.step).round() * self.step;
            if v > max + 1e-9 {
                v -= self.step;
            }
        }
        let changed = (v - self.value).abs() > 1e-12;
        self.value = v;
        changed.then_some(v)
    }

    pub fn progress(&self) -> f64 {
        if self.max > self.min {
            ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn at(&mut self, x: f64, rect: Rect) -> Option<f64> {
        let p = ((x - rect.x - INPUT_THUMB / 2.0) / (rect.w - INPUT_THUMB)).clamp(0.0, 1.0);
        self.set(self.min + p * (self.max - self.min))
    }

    pub fn pointer_down(&mut self, x: f64, rect: Rect) -> Option<f64> {
        if self.disabled {
            return None;
        }
        self.held = true;
        self.lift.go(1.0, self.reduced_motion);
        self.at(x, rect)
    }

    pub fn pointer_move(&mut self, x: f64, rect: Rect) -> Option<f64> {
        if !self.held {
            return None;
        }
        self.at(x, rect)
    }

    pub fn release(&mut self) {
        self.held = false;
        self.lift.go(0.0, self.reduced_motion);
    }

    /// Arrow keys: `steps` of `step`.
    pub fn nudge(&mut self, steps: f64) -> Option<f64> {
        if self.disabled {
            return None;
        }
        let step = if self.step > 0.0 {
            self.step
        } else {
            (self.max - self.min) / 100.0
        };
        self.set(self.value + steps * step)
    }

    pub fn step_frame(&mut self, dt: f64) -> bool {
        self.lift.step(dt)
    }

    pub fn lifted(&self) -> f64 {
        self.lift.value().clamp(0.0, 1.0)
    }
    pub fn thumb_scale(&self) -> f64 {
        0.6 + 0.4 * self.lift.value()
    }
    pub fn face_opacity(&self) -> f64 {
        1.0 - 0.95 * self.lifted()
    }
    pub fn lens_active(&self) -> bool {
        self.lift.value() > 0.01
    }

    /// The thumb's unscaled box within the slider's 40px high box.
    pub fn thumb_layout(&self, at: Rect) -> Rect {
        Rect::new(
            at.x + (at.w - 36.0) * self.progress() - 12.0,
            at.y,
            60.0,
            40.0,
        )
    }
    pub fn track(&self, at: Rect) -> Rect {
        Rect::new(at.x, at.y + 17.0, at.w, 6.0)
    }
    pub fn fill(&self, at: Rect) -> Rect {
        Rect::new(
            at.x,
            at.y + 17.0,
            (at.w - 36.0) * self.progress() + 18.0,
            6.0,
        )
    }
    /// The track and fill as seen through the lifted lens.
    pub fn magnified(&self, at: Rect) -> (Rect, Rect) {
        let h = 8.0 * (0.6 + 0.4 * self.lifted());
        let y = at.y + 20.0 - h / 2.0;
        let travel = (at.w - 36.0) * self.progress();
        let fill =
            travel + (travel * 4.0).min(18.0) + (18.0 - (at.w - 36.0 - travel) * 4.0).max(0.0);
        (Rect::new(at.x, y, at.w, h), Rect::new(at.x, y, fill, h))
    }
}
