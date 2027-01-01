pub fn centro(r: RectF) -> V2 {
    v2((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5)
}
pub fn tamanho(r: RectF) -> V2 {
    v2(r.right - r.left, r.bottom - r.top)
}
pub fn de_centro(c: V2, s: V2) -> RectF {
    RectF { left: c.x - s.x * 0.5, top: c.y - s.y * 0.5, right: c.x + s.x * 0.5, bottom: c.y + s.y * 0.5 }
}
/// Duas molas, uma por eixo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring2d {
    pub x: Spring,
    pub y: Spring,
}
impl Spring2d {
    pub fn new(v: V2) -> Self {
        Self { x: Spring::new(v.x), y: Spring::new(v.y) }
    }
    pub fn value(&self) -> V2 {
        v2(self.x.value, self.y.value)
    }
    pub fn velocity(&self) -> V2 {
        v2(self.x.velocity, self.y.velocity)
    }
    pub fn step(&mut self, t: V2, tuning: Tuning, dt: f32) -> bool {
        self.x.step(t.x, tuning, dt) | self.y.step(t.y, tuning, dt)
    }
    pub fn step_within(&mut self, t: V2, tuning: Tuning, dt: f32, precision: f32) -> bool {
        self.x.step_within(t.x, tuning, dt, precision) | self.y.step_within(t.y, tuning, dt, precision)
    }
    pub fn set(&mut self, v: V2) {
        *self = Self::new(v);
    }
}

/// Um retângulo com o centro e o tamanho em molas separadas: o que dá o jeito líquido às superfícies que mudam de forma.
#[derive(Clone, Copy, Debug, Default)]
pub struct SpringRect {
    pub center: Spring2d,
    pub size: Spring2d,
}
impl SpringRect {
    pub fn new(r: RectF) -> Self {
        Self { center: Spring2d::new(centro(r)), size: Spring2d::new(tamanho(r)) }
    }
    pub fn step(&mut self, target: RectF, center: Tuning, size: Tuning, dt: f32) -> bool {
        self.center.step(centro(target), center, dt) | self.size.step(tamanho(target), size, dt)
    }
    pub fn step_within(&mut self, target: RectF, center: Tuning, size: Tuning, dt: f32, precision: f32) -> bool {
        self.center.step_within(centro(target), center, dt, precision) | self.size.step_within(tamanho(target), size, dt, precision)
    }
    pub fn rect(&self) -> RectF {
        de_centro(self.center.value(), self.size.value().max(V2::splat(1.0)))
    }
}
/// o desfoque do conteúdo de uma superfície que acabou de começar a se formar
pub const BLUR_WHILE_FORMING: f32 = 10.0;
/// quanto o vidro de um popup existe no progresso `t`
pub fn popup_presence(t: f32) -> f32 {
    smoothstep(0.0, 0.4, t)
}
/// Um popup/menu/diálogo que cresce da origem (o botão que o abriu) e volta para ela ao fechar
#[derive(Clone, Copy, Debug, Default)]
pub struct Surgir {
    pub shape: SpringRect,
    pub t: Spring,
    pub vivo: bool,
}
/// um quadro do surgir: a forma agora, o progresso, a presença do vidro, a opacidade e o desfoque do conteúdo
#[derive(Clone, Copy, Debug)]
pub struct QuadroSurgir {
    pub shape: RectF,
    pub t: f32,
    pub presence: f32,
    pub show: f32,
    pub blur: f32,
    pub raio: f32,
    pub movendo: bool,
    /// fechou de vez: pode esconder a janela
    pub acabou: bool,
}
impl Surgir {
    /// `origem` = o controle que abriu; `cheio` = o retângulo aberto; `raio_cheio` = 22 no rust-glass
    pub fn passo(&mut self, aberto: bool, origem: RectF, cheio: RectF, raio_cheio: f32, dt: f32) -> QuadroSurgir {
        if aberto && !self.vivo {
            *self = Surgir { shape: SpringRect::new(origem), t: Spring::new(0.0), vivo: true };
        }
        let target = if aberto { cheio } else { origem };
        let (pt, st) = if aberto { (tuning(Tuning::new(0.36, 0.80)), tuning(Tuning::new(0.40, 0.72))) } else { (tuning(Tuning::new(0.30, 0.95)), tuning(Tuning::new(0.30, 0.95))) };
        let mut moving = self.shape.step_within(target, pt, st, dt, POINTS);
        moving |= self.t.step(aberto as u32 as f32, tuning(Tuning::new(if aberto { 0.30 } else { 0.24 }, 1.0)), dt);
        let acabou = !aberto && (!moving || self.t.value < 0.01);
        if acabou {
            self.vivo = false;
        }
        let t = self.t.value.clamp(0.0, 1.0);
        let shape = self.shape.rect();
        let raio = lerp((origem.bottom - origem.top) * 0.5, raio_cheio, t).min((shape.bottom - shape.top) * 0.5);
        QuadroSurgir {
            shape,
            t,
            presence: popup_presence(t),
            show: smoothstep(0.30, 0.85, t),
            blur: BLUR_WHILE_FORMING * (1.0 - smoothstep(0.30, 0.95, t)),
            raio,
            movendo: moving,
            acabou,
        }
    }
}
