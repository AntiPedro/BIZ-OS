// shell/src/dock.rs
/// Inverted smoothstep magnification falloff: 1 at cursor, 0 at d >= 1.
fn mag_falloff(d: f32) -> f32 {
    let d = d.abs().min(1.0);
    1.0 - 3.0 * d * d + 2.0 * d * d * d
}
/// Exact antiderivative of `mag_falloff` from 0 to u (clamped at +/-0.5).
fn mag_integral(u: f32) -> f32 {
    let d = u.abs().min(1.0);
    (d - d * d * d + 0.5 * d * d * d * d).copysign(u)
}
// apps/finder/src/main.rs
    const COLS: [(&str, u32); 9] = [("azul", 0x007AFF), ("roxo", 0x953D96), ("rosa", 0xF74F9E), ("vermelho", 0xE0383E), ("laranja", 0xF7821B), ("amarelo", 0xFCB827), ("verde", 0x62BA46), ("grafite", 0x8C8C8C), ("lavanda", 0x98A8D9)];
// apps/finder/src/base.rs
    pub const PATH_H: f32 = 26.0;
    pub const SEARCH_W: f32 = 190.0;
    pub const BTN: f32 = 28.0;
    pub const ROW_H: f32 = 24.0;
    pub const ICON: f32 = 16.0;
    pub const SIZE_W: f32 = 90.0;
    pub const KIND_W: f32 = 160.0;
    pub const DATE_W: f32 = 190.0;
// apps/ajustes/src/main.rs
const SIDE_GAP: f32 = 12.0;
const SEARCH_H: f32 = 28.0;
const PAD: f32 = 20.0;
const GROUP_R: f32 = 8.0;
const GROUP_GAP: f32 = 11.0;
