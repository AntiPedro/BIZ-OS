//! `src/internal/jelly.ts`: how a tab bar's or segmented control's lens gives.

#[derive(Clone, Copy, Debug)]
pub struct Give {
    pub stiffness: f64,
    pub damping: f64,
    /// How far behind it is, in seconds.
    pub lag: f64,
    /// The stretch for each px a second.
    pub gain: f64,
    /// The most it stretches.
    pub most: f64,
    pub flattens: (f64, f64),
    pub leans: f64,
}

pub const TAB_GIVE: Give = Give {
    stiffness: 109.0,
    damping: 8.24,
    lag: 0.356,
    gain: 9e-5,
    most: 0.189,
    flattens: (1.37, 2.43),
    leans: 0.195,
};
pub const SEGMENT_GIVE: Give = Give {
    stiffness: 116.0,
    damping: 7.27,
    lag: 0.266,
    gain: 6.56e-5,
    most: 0.171,
    flattens: (1.08, 0.59),
    leans: 0.201,
};

const KNOCK_STIFFNESS: f64 = 210.0;
const KNOCK_DAMPING: f64 = 13.6;
const KNOCK_LAG: f64 = 0.0386;
const KNOCK_GAIN: f64 = -2.36e-4;
/// The longest step the springs are worked out over, in seconds.
const STEP: f64 = 1.0 / 240.0;

fn knock_speed() -> f64 {
    -0.317 / KNOCK_STIFFNESS.sqrt()
}

/// Its scale each way, and how far it leans, as a share of its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub lean: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Jelly {
    give: Give,
    speed: f64,
    trail: f64,
    stretch: f64,
    before: f64,
    push: f64,
    bump: f64,
    bumping: f64,
    moving: bool,
}

impl Jelly {
    pub fn new(give: Give) -> Self {
        Jelly {
            give,
            speed: 0.0,
            trail: 0.0,
            stretch: 0.0,
            before: 0.0,
            push: 0.0,
            bump: 0.0,
            bumping: 0.0,
            moving: false,
        }
    }

    pub fn is_moving(&self) -> bool {
        self.moving
    }

    /// Gives as the lens moves from here on, until it's at rest.
    pub fn start(&mut self) {
        self.moving = true;
    }

    /// Knocked by a press that sends it `distance` px.
    pub fn knock(&mut self, distance: f64) {
        self.push += (distance * KNOCK_GAIN) / KNOCK_LAG;
        self.start();
    }

    /// Back to its own shape at once.
    pub fn stop(&mut self) {
        *self = Jelly::new(self.give);
    }

    /// A frame of `dt` seconds, in which the lens moves at `now` px a second.
    pub fn step(&mut self, dt: f64, now: f64) {
        let dt = dt.min(crate::spring::MAX_DT);
        if !self.moving || dt <= 0.0 {
            return;
        }
        let give = self.give;
        let steps = (dt / STEP).ceil().max(1.0) as u32;
        let h = dt / steps as f64;
        let smooth = 1.0 - (-h / give.lag).exp();
        let fade = (-h / KNOCK_LAG).exp();
        let mut rate = 0.0;
        for i in 1..=steps {
            let at = self.before + ((now - self.before) * i as f64) / steps as f64;
            self.speed += (at * give.gain - self.speed) * smooth;
            rate = give.stiffness * (self.speed - self.trail) - give.damping * self.stretch;
            self.stretch += rate * h;
            self.trail += self.stretch * h;
            self.push *= fade;
            self.bumping +=
                (KNOCK_STIFFNESS * (self.push - self.bump) - KNOCK_DAMPING * self.bumping) * h;
            self.bump += self.bumping * h;
        }
        self.before = now;
        let moving = now.abs() > 1.0
            || self.stretch.abs() + self.bump.abs() + self.push.abs() > 5e-4
            || rate.abs() + self.bumping.abs() > 0.01;
        if !moving {
            self.stop();
        }
    }

    pub fn shape(&self) -> Shape {
        let g = self.give;
        let s =
            g.most * ((self.stretch + self.bump + knock_speed() * self.bumping) / g.most).tanh();
        Shape {
            x: 1.0 + s,
            y: 1.0 - g.flattens.0 * s - g.flattens.1 * s * s,
            lean: -g.leans * s,
        }
    }
}
