//! `src/internal/press.ts`: glass grows and stretches under a press.
use crate::spring::Spring;

#[derive(Clone, Copy, Debug)]
pub struct Feel {
    /// How many px the longer side grows while pressed.
    pub grow: f64,
    pub press: (f64, f64),
    pub release: (f64, f64),
}

pub const POINTER: Feel = Feel {
    grow: 6.0,
    press: (417.6, 29.2),
    release: (230.0, 23.7),
};
pub const TOUCH: Feel = Feel {
    grow: 15.0,
    press: (515.0, 27.3),
    release: (250.0, 11.8),
};
/// A key's press shows for at least this long, in seconds.
pub const HELD: f64 = 0.120;

/// CSS `cubic-bezier(x1, y1, x2, y2)` at time `t`.
pub fn bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let at = |a: f64, b: f64, u: f64| {
        3.0 * (1.0 - u) * (1.0 - u) * u * a + 3.0 * (1.0 - u) * u * u * b + u * u * u
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// The element's box, in logical px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    /// Scaled about its centre and moved, as CSS `scale` and `translate` do.
    pub fn transformed(&self, sx: f64, sy: f64, tx: f64, ty: f64) -> Rect {
        let (cx, cy) = self.center();
        let (w, h) = (self.w * sx, self.h * sy);
        Rect {
            x: cx - w / 2.0 + tx,
            y: cy - h / 2.0 + ty,
            w,
            h,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pointer {
    x: f64,
    y: f64,
    rect: Rect,
    feel: Feel,
}

#[derive(Clone, Copy, Debug)]
pub struct Press {
    springs: [Spring; 4],
    pointer: Option<Pointer>,
    /// Seconds a key's press has shown, and whether the key is up.
    key: Option<(f64, bool)>,
    /// Where the press is lit from, as shares of the box (`--lg-x`, `--lg-y`).
    pub light: (f64, f64),
    /// `--lg-press-stretch`: false is `none`.
    pub stretches: bool,
    pub reduced_motion: bool,
    /// Seconds since the press let go, for the CSS transitions that fade it.
    since_release: f64,
}

impl Default for Press {
    fn default() -> Self {
        let s = |v| Spring::new(v, POINTER.release);
        Press {
            springs: [s(1.0), s(1.0), s(0.0), s(0.0)],
            pointer: None,
            key: None,
            light: (0.5, 0.5),
            stretches: true,
            reduced_motion: false,
            since_release: 1.0,
        }
    }
}

impl Press {
    pub fn pressed(&self) -> bool {
        self.pointer.is_some() || self.key.is_some()
    }

    /// The press's background: at once, and back over 200ms `ease`.
    pub fn highlight(&self) -> f64 {
        if self.pressed() {
            1.0
        } else {
            1.0 - bezier(0.25, 0.1, 0.25, 1.0, self.since_release / 0.2)
        }
    }

    /// The glow under the pointer: at once, and out over 220ms `ease-in-out`.
    pub fn glow(&self) -> f64 {
        if self.pressed() {
            1.0
        } else {
            1.0 - bezier(0.42, 0.0, 0.58, 1.0, self.since_release / 0.22)
        }
    }

    /// `(scale_x, scale_y, translate_x, translate_y)`.
    pub fn transform(&self) -> (f64, f64, f64, f64) {
        let [a, b, c, d] = self.springs;
        (a.value(), b.value(), c.value(), d.value())
    }

    fn target(&mut self, next: [f64; 4], tune: (f64, f64)) {
        for (spring, to) in self.springs.iter_mut().zip(next) {
            spring.tune(tune);
            spring.go(to, self.reduced_motion);
        }
    }

    pub fn down(&mut self, x: f64, y: f64, rect: Rect, touch: bool) {
        if self.pointer.is_some() {
            return;
        }
        self.lift_key();
        let feel = if touch { TOUCH } else { POINTER };
        self.pointer = Some(Pointer { x, y, rect, feel });
        self.track(x, y);
    }

    pub fn track(&mut self, x: f64, y: f64) {
        let Some(p) = self.pointer else { return };
        let Rect { w, h, .. } = p.rect;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.light = ((x - p.rect.x) / w, (y - p.rect.y) / h);
        let base = 1.0 + p.feel.grow / w.max(h);
        let aspect = w / h;
        let dx = (x - p.x) / aspect;
        let dy = y - p.y;
        let length = dx.hypot(dy);
        if length == 0.0 || !self.stretches {
            return self.target([base, base, 0.0, 0.0], p.feel.press);
        }
        let (nx, ny) = (dx / length, dy / length);
        let rubber = 1.0 - 1.0 / (1.0 + length / h / (5.0 * aspect));
        let stretch = 1.0 + (6.0 / h) * rubber * (nx.abs() - ny.abs()).abs();
        let horizontal = nx.abs() > ny.abs();
        self.target(
            [
                base * if horizontal { stretch } else { 1.0 / stretch },
                base * if horizontal { 1.0 / stretch } else { stretch },
                nx * 8.0 * rubber,
                ny * 8.0 * rubber,
            ],
            p.feel.press,
        );
    }

    pub fn up(&mut self) {
        let Some(p) = self.pointer.take() else { return };
        self.target([1.0, 1.0, 0.0, 0.0], p.feel.release);
    }

    /// Enter or Space down: lights and grows from the middle.
    pub fn key_down(&mut self, rect: Rect) {
        if self.key.is_some() || self.pointer.is_some() {
            return;
        }
        self.key = Some((0.0, false));
        self.light = (0.5, 0.5);
        let grown = 1.0 + POINTER.grow / rect.w.max(rect.h).max(1.0);
        self.target([grown, grown, 0.0, 0.0], POINTER.press);
    }

    pub fn key_up(&mut self) {
        if let Some((_, up)) = &mut self.key {
            *up = true;
        }
    }

    fn lift_key(&mut self) {
        if self.key.take().is_some() && self.pointer.is_none() {
            self.target([1.0, 1.0, 0.0, 0.0], POINTER.release);
        }
    }

    pub fn step(&mut self, dt: f64) -> bool {
        let mut moved = false;
        if self.pressed() {
            self.since_release = 0.0;
        } else if self.since_release < 0.25 {
            self.since_release += dt;
            moved = true;
        }
        if let Some((since, up)) = self.key {
            let since = since + dt;
            self.key = Some((since, up));
            moved = true;
            if up && since >= HELD {
                self.lift_key();
            }
        }
        for s in &mut self.springs {
            moved |= s.step(dt);
        }
        moved
    }
}
