// comum/src/ctxmenu.rs
const PAD_Y: f32 = 5.0;
const INSET: f32 = 5.0;
const ITEM_H: f32 = 22.0;
const SEP_H: f32 = 11.0;
const HDR_H: f32 = 20.0;
const FONT_SZ: f32 = 13.0;
const HDR_FONT: f32 = 11.0;
const RADIUS: f32 = 4.0;
const MIN_W: f32 = 190.0;
const MAX_W: f32 = 380.0;
const DOT_D: f32 = 12.0;
const DOT_PITCH: f32 = 20.0;
const DOT_ROW_H: f32 = 22.0;
const ICON_CX: f32 = 23.0;
const ICON_TEXT_L: f32 = 34.0;
/// Medidas do menu do Tahoe (guia macOS26-Theme-Reference, seção 31): item de 24, separador de 11, 5 de folga, texto em
/// x 14 sem ícones e em x 33 com a coluna de ícones, destaque em cápsula de raio ~8
fn sep_h() -> f32 {
    if tahoe() {
        11.0
    } else {
        SEP_H
    }
}
fn item_h() -> f32 {
    if tahoe() {
        24.0
    } else {
        ITEM_H
    }
}
fn pad_y() -> f32 {
    if golden() {
        5.5
    } else if tahoe() {
        5.0
    } else {
        PAD_Y
    }
}
fn inset() -> f32 {
    if system1() {
        return 0.0; // System 1: a inversão vai de borda a borda
    }
    // Sequoia: o destaque a 5,5 da borda (11 px no print a 2x)
    if golden() || sequoia() {
        5.5
    } else {
        INSET
    }
}
fn icon_cx() -> f32 {
    if golden() {
        23.0
    } else if tahoe() {
        22.5
    } else {
        ICON_CX
    }
}
fn hot_r() -> f32 {
    if system1() {
        0.0
    } else if golden() {
        7.0
    } else if tahoe() {
        8.0
    } else {
        RADIUS
    }
}
/// raio do canto do menu (macOS 27: 11; Tahoe: 12)
fn card_r() -> f32 {
    if system1() {
        0.0
    } else if golden() {
        11.0
    } else if sequoia() {
        6.0
    } else {
        12.0
    }
}
// shell/src/mesa.rs
fn measure(m:&mut Medidas,icon:f32,txt:f32,esp:f32){
    m.icon = icon;
    m.texto = txt;
    m.label_h = (txt * 2.67).round(); // duas linhas de nome
    m.cell_w = (icon + 42.0 + esp).max(icon + 8.0);
    m.cell_h = (icon + 12.0 + m.label_h + esp).max(icon + m.label_h);
}
