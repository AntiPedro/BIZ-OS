//! `src/internal/spring.ts`: damped springs solved in closed form.
//!
//! The browser version drives every spring from one `requestAnimationFrame`
//! loop; here each owner steps its own springs with the frame's `dt`.

/// The longest step a frame is allowed to be, in seconds.
pub const MAX_DT: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    value: f64,
    target: f64,
    velocity: f64,
    pub stiffness: f64,
    pub damping: f64,
    moving: bool,
}

impl Spring {
    pub fn new(value: f64, (stiffness, damping): (f64, f64)) -> Self {
        Spring {
            value,
            target: value,
            velocity: 0.0,
            stiffness,
            damping,
            moving: false,
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    /// How fast it's moving, in its units a second.
    pub fn velocity(&self) -> f64 {
        self.velocity
    }
    pub fn is_moving(&self) -> bool {
        self.moving
    }

    /// Heads for `target`.
    pub fn set(&mut self, target: f64) {
        self.target = target;
        self.moving = true;
    }

    /// Thrown at `velocity`, in its units a second, where a drag let go of it.
    pub fn throw(&mut self, target: f64, velocity: f64) {
        self.velocity = velocity;
        self.set(target);
    }

    /// There at once: `instant`, a hidden window, or reduced motion.
    pub fn jump(&mut self, target: f64) {
        self.target = target;
        self.value = target;
        self.velocity = 0.0;
        self.moving = false;
    }

    /// `set`, or `jump` under reduced motion.
    pub fn go(&mut self, target: f64, reduced_motion: bool) {
        if reduced_motion {
            self.jump(target)
        } else {
            self.set(target)
        }
    }

    pub fn tune(&mut self, (stiffness, damping): (f64, f64)) {
        self.stiffness = stiffness;
        self.damping = damping;
    }

    pub fn stop(&mut self) {
        self.moving = false;
    }

    /// Moves it on by a frame of `dt` seconds; says whether it moved.
    pub fn step(&mut self, dt: f64) -> bool {
        if !self.moving {
            return false;
        }
        self.advance(dt.clamp(0.0, MAX_DT));
        if (self.value - self.target).abs() < 1e-4 && self.velocity.abs() < 1e-3 {
            self.value = self.target;
            self.velocity = 0.0;
            self.moving = false;
        }
        true
    }

    fn advance(&mut self, dt: f64) {
        let x = self.value - self.target;
        let v = self.velocity;
        let half = self.damping / 2.0;
        let discriminant = half * half - self.stiffness;
        if discriminant.abs() < 1e-4 {
            let decay = (-half * dt).exp();
            let b = v + half * x;
            self.value = self.target + decay * (x + b * dt);
            self.velocity = decay * (v - half * b * dt);
        } else if discriminant > 0.0 {
            let root = discriminant.sqrt();
            let r1 = -half + root;
            let r2 = -half - root;
            let a = (v - r2 * x) / (r1 - r2);
            let b = x - a;
            self.value = self.target + a * (r1 * dt).exp() + b * (r2 * dt).exp();
            self.velocity = a * r1 * (r1 * dt).exp() + b * r2 * (r2 * dt).exp();
        } else {
            let omega = (-discriminant).sqrt();
            let decay = (-half * dt).exp();
            let (sin, cos) = (omega * dt).sin_cos();
            self.value = self.target + decay * (x * cos + ((v + half * x) / omega) * sin);
            self.velocity = decay * (v * cos - ((half * v + self.stiffness * x) / omega) * sin);
        }
    }
}
