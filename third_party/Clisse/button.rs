//! `src/button.tsx`: press, and the spinner taking the icon's place.
use crate::press::Press;
use crate::spring::Spring;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Glass,
    Filled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
    #[default]
    Lg,
}

impl Size {
    /// `(--lg-control-size, --lg-control-pad, --lg-control-font)`.
    pub fn metrics(self) -> (f64, f64, f64) {
        match self {
            Size::Sm => (28.0, 12.0, 13.0),
            Size::Md => (32.0, 14.0, 13.0),
            Size::Lg => (40.0, 16.0, 14.0),
        }
    }
}

pub const GAP: f64 = 8.0;
pub const ICON: f64 = 20.0;
const SPINNER: f64 = 16.0;

#[derive(Clone, Debug)]
pub struct Button {
    pub label: Option<String>,
    pub has_icon: bool,
    pub variant: Variant,
    pub destructive: bool,
    /// `tint`, sRGB 0..=255 and alpha.
    pub tint: Option<[f32; 4]>,
    pub size: Size,
    pub disabled: bool,
    pub press: Press,
    loading: bool,
    /// Whether a spinner is there at all, and how far in it is (`--lg-spin`).
    spinning: bool,
    spin: Spring,
    width: Spring,
    morphing: bool,
    pub reduced_motion: bool,
}

impl Button {
    pub fn new(label: impl Into<String>) -> Self {
        Button {
            label: Some(label.into()),
            has_icon: false,
            variant: Variant::Glass,
            destructive: false,
            tint: None,
            size: Size::Lg,
            disabled: false,
            press: Press::default(),
            loading: false,
            spinning: false,
            spin: Spring::new(1.0, (600.0, 46.0)),
            width: Spring::new(0.0, (600.0, 46.0)),
            morphing: false,
            reduced_motion: false,
        }
    }

    /// A circle with only an icon; `label` is what assistive tech reads.
    pub fn icon_only(&self) -> bool {
        self.has_icon && self.label.is_none()
    }

    pub fn loading(&self) -> bool {
        self.loading
    }

    /// Loading takes no presses but keeps its focus and look.
    pub fn activates(&self) -> bool {
        !self.loading && !self.disabled
    }

    /// How far in the spinner is, or None with no spinner.
    pub fn spin(&self) -> Option<f64> {
        self.spinning.then(|| self.spin.value().clamp(0.0, 1.0))
    }

    /// The width laid out, given the label's measured width in px.
    pub fn natural_width(&self, text: f64, spin: Option<f64>) -> f64 {
        let (height, pad, _) = self.size.metrics();
        if self.label.is_none() {
            return height;
        }
        match (self.has_icon, spin) {
            // With an icon the spinner takes its place.
            (true, Some(_)) => (pad - 4.0) + SPINNER + GAP + text + pad,
            (true, None) => (pad - 4.0) + ICON + GAP + text + pad,
            // Without, it slides in beside the label (`data-slide`).
            (false, Some(s)) => (pad - 4.0) + SPINNER + (s - 1.0) * 20.0 + GAP + text + pad,
            (false, None) => pad + text + pad,
        }
    }

    pub fn set_loading(&mut self, loading: bool, text: f64) {
        if loading == self.loading {
            return;
        }
        let from = self.current_width(text);
        self.loading = loading;
        let slides = !self.has_icon && self.label.is_some();
        if loading {
            if !self.spinning {
                self.spin.jump(0.0);
            }
            self.spinning = true;
            self.spin.go(1.0, self.reduced_motion);
        } else if slides {
            self.spin.go(0.0, self.reduced_motion);
        } else {
            self.spinning = false;
        }
        if self.spinning && self.reduced_motion && !loading {
            self.spinning = false;
        }
        let goal = self.natural_width(text, loading.then_some(1.0));
        if (from - goal).abs() > f64::EPSILON && !self.reduced_motion {
            if !self.morphing {
                self.width.jump(from);
            }
            self.morphing = true;
            self.width.set(goal);
        } else {
            self.morphing = false;
        }
    }

    /// The width it's drawn at this frame.
    pub fn current_width(&self, text: f64) -> f64 {
        if self.morphing {
            self.width.value()
        } else {
            self.natural_width(text, self.spin())
        }
    }

    pub fn step(&mut self, dt: f64) -> bool {
        let a = self.press.step(dt);
        let b = self.spin.step(dt);
        let c = self.width.step(dt);
        if self.spinning && !self.loading && !self.spin.is_moving() && self.spin.value() == 0.0 {
            self.spinning = false;
        }
        if self.morphing && !self.width.is_moving() {
            self.morphing = false;
        }
        a | b | c
    }
}

/// The spinner's spoke opacity `t` seconds in (`@keyframes lg-spinner`, 0.8s).
pub fn spoke_opacity(spoke: u32, t: f64) -> f64 {
    let delay = -0.8 + 0.1 * spoke as f64;
    let p = ((t - delay) / 0.8).rem_euclid(1.0);
    if p < 0.125 {
        0.05 + (0.6 - 0.05) * (p / 0.125)
    } else {
        0.6 - (0.6 - 0.05) * ((p - 0.125) / 0.875)
    }
}
