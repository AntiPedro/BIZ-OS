// Extracted from the user-supplied BızOS_2.0-main/rust-teste package.
// shell/src/dock.rs: Golden Gate metrics, magnification and bounce.
// shell/src/menubar.rs: menu height and spacing.
// comum/src/vidro.rs: glass parameters. apps/safari/src/ui.rs: address field.
// See GOLDEN.md for adapter boundaries and provenance.
fn pad_top() -> f32 {
    d().tile * if tahoe() { 0.156 } else if leo() { 0.06 } else { 0.099 }
}
fn pad_bottom() -> f32 {
    d().tile * if tahoe() { 0.148 } else if leo() { 0.36 } else { 0.196 }
}
fn pad_x() -> f32 {
    d().tile * if tahoe() { 0.125 } else if leo() { 0.55 } else { 0.041 }
}
fn margin() -> f32 {
    if d().margem_pt >= 0.0 {
        d().margem_pt
    } else {
        d().tile * if leo() { 0.0 } else { 0.10 }
    }
}
fn sep_w() -> f32 {
    d().tile * if tahoe() { 0.484 } else if leo() { 0.80 } else { 0.40 }
}
fn slot() -> f32 {
    d().tile * if tahoe() { 1.0625 } else if leo() { 1.17 } else { 1.076 } + d().espaco
}
fn dock_radius() -> f32 {
    if s1() {
        0.0
    } else if d().raio_pct >= 0.0 {
        (d().tile + pad_top() + pad_bottom()) * 0.5 * d().raio_pct
    } else {
        d().tile * if tahoe() { 0.40 } else { 0.28 }
    }
}
fn mag_integral(u: f32) -> f32 {
    let d = u.abs().min(1.0);
    (d - d * d * d + 0.5 * d * d * d * d).copysign(u)
}
const HOP_MS_BASE: f64 = 620.0;
/// um pulo do ícone, na velocidade das animações (Ajustes > "Velocidade das animações")
fn hop_ms() -> f64 {
    HOP_MS_BASE / anim::rapidez() as f64
}
fn bounce_hop(ms: f64, period: f64) -> f32 {
    if !ms.is_finite() || ms <= 0.0 || period <= 0.0 {
        return 0.0;
    }
    if comum::liquido::em_tudo() && !anim::reduce_motion() {
        // "Animações líquidas": cada pulo é o impulso de uma mola do rust-glass (BOUNCY, amortecimento 0,68): sobe
        // rápido, desacelera e pousa no fim do pulo (o primeiro zero do seno amortecido cai no fim do período)
        let u = (ms / period).rem_euclid(1.0) as f32;
        let z = comum::liquido::Tuning::BOUNCY.damping;
        let wd = std::f32::consts::PI; // em unidades do período
        let w = wd / (1.0 - z * z).sqrt();
        let h = |u: f32| (-z * w * u).exp() * (wd * u).sin();
        let pico = (wd.atan2(z * w) / wd).clamp(0.0, 1.0); // onde o impulso é máximo
        return (h(u) / h(pico).max(1e-3)).max(0.0);
    }
    let u = (ms / period).rem_euclid(1.0) as f32;
    4.0 * u * (1.0 - u)
}
const BAR_PT_SEQUOIA: f32 = 24.0;
pub fn bar_pt() -> f32 {
    (if liquid::on() {
        30.0
    } else if liquid::system1() {
        20.0 // System 1: a barra de 20 pixels do Mac de 1984
    } else if liquid::leopard() {
        22.0
    } else {
        BAR_PT_SEQUOIA
    }) + bar_extra()
}
fn pad() -> f32 {
    if liquid::on() || tema_seq() {
        8.0
    } else {
        10.0
    }
}
fn tema_seq() -> bool {
    !liquid::on() && !liquid::leopard()
}
fn contorno_de(v: &str) -> f32 {
    v.trim().trim_end_matches('%').parse::<f32>().unwrap_or(100.0).clamp(0.0, 200.0) / 100.0
}

// Common vidro::borda scalar expressions, detached from the D2D calls.
fn glass(w:f32,h:f32,dark:bool,clara:bool,k:f32)->(f32,f32,f32){
    let span = w.min(h) * 0.5 + w.max(h) * 0.18; // até onde o brilho de cada canto chega
    let gain = (if dark { 0.75 } else { 0.95 }) * k;
    let a = (if clara {
        if dark {
            0.24
        } else {
            0.42
        }
    } else if dark {
        0.16
    } else {
        0.22
    }) * k;
    (span,gain,a)
}

pub const BARRA: f32 = 52.0;
fn campo(l:Layout,r:RectF,esq:f32,dir:f32)->RectF{
    let larg_desejada = if liquid() { (l.w * 0.41).clamp(260.0, 700.0) } else { ((l.w - r.left) * 0.5).clamp(260.0, 760.0) };
    let larg = larg_desejada.min(dir - esq).max(120.0);
    let mut cx = l.w / 2.0;
    if cx - larg / 2.0 < esq {
        cx = esq + larg / 2.0;
    }
    if cx + larg / 2.0 > dir {
        cx = dir - larg / 2.0;
    }
    let campo = if liquid() { rf(cx - larg / 2.0, 8.0, cx + larg / 2.0, 44.0) } else { rf(cx - larg / 2.0, 11.0, cx + larg / 2.0, 41.0) };
    campo
}
