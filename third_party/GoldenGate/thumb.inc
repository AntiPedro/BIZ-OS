#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}
pub const fn v2(x: f32, y: f32) -> V2 {
    V2 { x, y }
}
impl V2 {
    pub const ZERO: V2 = v2(0.0, 0.0);
    pub fn splat(v: f32) -> V2 {
        v2(v, v)
    }
    pub fn lerp(self, o: V2, t: f32) -> V2 {
        v2(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Thumb {
    /// centro no eixo do movimento, da borda esquerda do controle
    pub pos: Spring,
    pub lift: Spring,
    chase: Spring,
}
#[derive(Clone, Copy, Debug)]
pub struct ThumbFrame {
    pub size: V2,
    pub base: V2,
    pub lift: f32,
    pub bend: f32,
    pub at_rest: bool,
    /// ainda se mexendo (o `request_repaint` do rust-glass)
    pub movendo: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct ThumbFlex {
    pub chase: Tuning,
    pub amount: f32,
    pub at: f32,
    pub width: f32,
    pub settle: Tuning,
}
impl ThumbFlex {
    pub const THUMB: ThumbFlex = ThumbFlex { chase: Tuning::new(0.628, 0.5), amount: 0.159, at: 2.4, width: 1.0, settle: Tuning::new(0.36, 0.76) };
    pub const BLOB: ThumbFlex = ThumbFlex { chase: Tuning::new(0.42, 0.90), amount: 0.16, at: 2.3, width: 1.0, settle: Tuning::new(0.20, 0.95) };
    pub fn liquid(self, liquidity: f32) -> ThumbFlex {
        let l = liquidity.clamp(0.0, 1.0);
        let (amount, response, damping) = if l <= 0.5 {
            let t = l / 0.5;
            (self.amount * t, lerp(0.25, self.chase.response, t), lerp(1.0, self.chase.damping, t))
        } else {
            let t = (l - 0.5) / 0.5;
            (self.amount * (1.0 + 0.6 * t), self.chase.response * (1.0 + 1.4 * t), self.chase.damping * (1.0 - 0.35 * t))
        };
        ThumbFlex { chase: Tuning::new(response, damping), amount, ..self }
    }
}
impl Thumb {
    /// `raised` mantém a gota levantada; `rest` e `lifted` são os tamanhos dela
    pub fn step(&mut self, dt: f32, target: f32, follow: Tuning, raised: bool, rest: V2, lifted: V2) -> ThumbFrame {
        let k = (rest.y / 24.0).clamp(1.0, 3.0);
        let flex = ThumbFlex { at: ThumbFlex::THUMB.at * k, ..ThumbFlex::THUMB }.liquid(Material::LENS.liquidity);
        self.step_flex(dt, target, follow, raised, rest, lifted, flex)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_flex(&mut self, dt: f32, target: f32, follow: Tuning, raised: bool, rest: V2, lifted: V2, flex: ThumbFlex) -> ThumbFrame {
        let follow = tuning(follow);
        let mut moving = self.pos.step_within(target, follow, dt, POINTS);
        let far = (self.pos.value - target).abs() > rest.x * 0.18;
        let up = raised || (far && self.lift.value > 0.3);
        let t = if up { Tuning::new(0.27, 0.72) } else { flex.settle };
        moving |= self.lift.step(up as u32 as f32, tuning(t), dt);
        let lift = self.lift.value.max(0.0);
        let base = rest.lerp(lifted, lift);
        let stretch = base.x.max(base.y) * flex.amount / (flex.at * 1000.0) * (0.2 + 0.8 * lift.min(1.0));
        let rate = std::f32::consts::TAU / flex.chase.response.max(0.01);
        let precision = POINTS / (stretch * rate).max(1e-6);
        moving |= self.chase.step_within(self.pos.velocity, flex.chase, dt, precision);
        let u = self.chase.velocity / 1000.0;
        let s = if reduzir_movimento() { 0.0 } else { flex.amount * (u / flex.at).tanh() };
        let w = 1.0 + s * (0.2 + 0.8 * lift.min(1.0));
        ThumbFrame { size: v2(base.x * w.powf(flex.width), base.y / w), base, lift, bend: (self.pos.velocity / 1800.0).clamp(-0.35, 0.35), at_rest: !moving && !raised, movendo: moving }
    }
}
