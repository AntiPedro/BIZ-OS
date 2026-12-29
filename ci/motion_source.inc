mod anim {
pub fn bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let bx = |u: f32| {
        let v = 1.0 - u;
        3.0 * v * v * u * x1 + 3.0 * v * u * u * x2 + u * u * u
    };
    let by = |u: f32| {
        let v = 1.0 - u;
        3.0 * v * v * u * y1 + 3.0 * v * u * u * y2 + u * u * u
    };
    let dx = |u: f32| {
        let v = 1.0 - u;
        3.0 * v * v * x1 + 6.0 * v * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let mut u = t;
    for _ in 0..6 {
        let (e, d) = (bx(u) - t, dx(u));
        if e.abs() < 1e-4 || d.abs() < 1e-6 {
            break;
        }
        u -= e / d;
    }
    if !(0.0..=1.0).contains(&u) || (bx(u) - t).abs() > 1e-3 {
        // garantia: bisseção
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        u = t;
        for _ in 0..30 {
            let x = bx(u);
            if (x - t).abs() < 1e-5 {
                break;
            }
            if x < t {
                lo = u;
            } else {
                hi = u;
            }
            u = (lo + hi) / 2.0;
        }
    }
    by(u)
}
}
fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}
pub(crate) fn genie_fade(p: f32) -> f32 {
    1.0 - smooth(0.88, 1.0, p)
}
fn genie_scurve(u: f32) -> f32 {
    let us = clamp01(u).powf(1.22);
    0.5 - 0.5 * (std::f32::consts::PI * us).cos()
}
fn strip(p:f32,v0:f32,v1:f32,w_:BoxY,sl:BoxY)->(f32,f32,f32,f32){
    let (wh, sh) = ((w_.bottom - w_.top) as f32, (sl.bottom - sl.top) as f32);
    // Fase 1 (0..0.42): as laterais curvam fundo em S em direção ao ícone do Dock enquanto o topo ainda segura
    let f_t = clamp01(p / 0.42);
    let funnel = 0.5 - 0.5 * (std::f32::consts::PI * f_t).cos();
    // Fase 2: o pé entra cedo (0.06..0.80) e o topo espera o funil abrir (0.34..1.00), escorrendo com aceleração
    let ypos = |v: f32| {
        let start = 0.34 * (1.0 - v) + 0.06 * v;
        let end = 1.00 * (1.0 - v) + 0.80 * v;
        let u = clamp01((p - start) / (end - start));
        let k = anim::bezier(u, 0.32, 0.0, 0.22, 1.0);
        let y0 = w_.top as f32 + v * wh;
        let y1 = sl.top as f32 + v * sh;
        y0 + (y1 - y0) * k
    };
    let (ya, yb) = (ypos(v0), ypos(v1));
    let ym = (ya + yb) / 2.0;
    let y_top = w_.top as f32;
    let y_bot = (sl.top as f32).max(y_top + 40.0);
    let u_y = clamp01((ym - y_top) / (y_bot - y_top));
    let k = genie_scurve(u_y) * funnel;
    (w_.left as f32 + (sl.left - w_.left) as f32 * k, w_.right as f32 + (sl.right - w_.right) as f32 * k, ya, yb)
}
const COLS: usize = 7;
fn cell_center(g: &Geo, k: usize) -> Ponto {
    pt(g.left + (k % COLS) as f32 * g.step, g.top + (k / COLS) as f32 * g.row_step)
}
const SMALL: f32 = 170.0;
const GAP: f32 = 16.0;
const RADIUS_SEQ: f32 = 21.0;
const MARGIN: f32 = 16.0;

fn menu_alpha(a: f32,st:Style) -> f32 {

    let mut a = a;
    if st.tint_k < 0.5 {
        a *= 0.25 + 1.5 * st.tint_k; // menus: no mínimo 25 % (texto legível)
    } else {
        a += (1.0 - a) * (st.tint_k - 0.5) * 1.4;
    }
    if st.reduce {
        return a.max(0.97);
    }
    if st.liquid {
        a = if st.tinted { a + (1.0 - a) * 0.3 } else { a * 0.72 };
    }
    a.clamp(0.0, 1.0)
}

fn tile_alpha(dark:bool,fill:f32)->f32{
    (if dark { 0.10 } else { 0.42 }) * fill
}

const ROW_H: f32 = 24.0;
const NAME_X: f32 = 51.0;
const ICON_X: f32 = 25.0;

const G_RULER0: f32 = 68.0;
const G_RULER1: f32 = 100.0;
const G_TITLE: f32 = 32.0;
const TBAR: f32 = 40.0;

const GROUP_R: f32 = 8.0;
const SIDE_GAP: f32 = 12.0;
const PAD: f32 = 20.0;
const GROUP_GAP: f32 = 11.0;

const HEADH: f32 = 40.0;
