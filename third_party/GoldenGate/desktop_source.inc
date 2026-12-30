const MARGIN_R: f32 = 10.0;
const MARGIN_T: f32 = 8.0;
const LABEL_GAP: f32 = 5.0;
fn cell_rect(col: i32, row: i32) -> RectF {
    let (w, k, m) = (work(), sc(), &s().m);
    let x = w.right as f32 - MARGIN_R * k - (col + 1) as f32 * m.cell_w * k;
    let y = w.top as f32 + MARGIN_T * k + row as f32 * m.cell_h * k;
    rf(x, y, x + m.cell_w * k, y + m.cell_h * k)
}
    pub const ROW_H: f32 = 24.0;
    pub const ICON: f32 = 16.0;
fn lights() -> [u32;3] {
    [col(1.0, 0.373, 0.341, 1.0), col(0.996, 0.737, 0.18, 1.0), col(0.157, 0.784, 0.251, 1.0)]
}
fn hands(t:Time)->[Point;4]{
    let c=pt(0.,0.);
        let hm = (t.wHour as f64 % 12.0 + t.wMinute as f64 / 60.0) * PI / 6.0;
        let mm = (t.wMinute as f64 + t.wSecond as f64 / 60.0) * PI / 30.0;
        let ss = t.wSecond as f64 * PI / 30.0;
        let ponta = |a_: f64, r: f32| pt(c.x + a_.sin() as f32 * r, c.y - a_.cos() as f32 * r);
    [ponta(hm,26.),ponta(mm,40.),ponta(ss,46.),ponta(ss,-8.)]
}
fn numeral(n:i32)->Point {
    let c=pt(0.,0.);
            let an = n as f64 * PI / 6.0;
            let (nx, ny) = (c.x + an.sin() as f32 * 43.0, c.y - an.cos() as f32 * 43.0);
    pt(nx,ny)
}

fn erf(x: f32) -> f32 {
    let s = x.signum();
    let x = x.abs() as f64;
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-x * x).exp();
    s * y as f32
}
const PAD_X: f32 = 5.0;
const PAD_Y: f32 = 4.0;
const DEF_FG: u32 = 0xF2F2F2;
const DEF_BG: u32 = 0x1E1E1E;
