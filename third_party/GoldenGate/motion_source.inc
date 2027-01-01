include!("genie.inc");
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
