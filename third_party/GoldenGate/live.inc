// Golden Gate • shell/src/genio.rs
const MAX_STRIPS: i32 = 120; // uma faixa a cada ~5 px de janela: a curva do funil sem degraus
pub(crate) const DURATION: f32 = 0.52; // s, ritmo equilibrado do efeito Gênio no macOS
// shell/src/mesa.rs
const KIND_NAMES: [&str; 9] = ["Capturas de Tela", "Documentos", "Filmes", "Imagens", "Músicas", "PDFs", "Planilhas", "Apresentações", "Outros"];
fn kind_of(it: &Item) -> i32 {
    if it.dir || it.stack {
        return -1;
    }
    let x = ext_of(&it.path);
    let x = x.as_str();
    if matches!(x, ".lnk" | ".url" | ".appref-ms") {
        return -1;
    }
    if [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".heic", ".tif", ".tiff", ".svg", ".ico", ".avif", ".raw", ".cr2", ".nef"].contains(&x) {
        let n = lower(&it.name);
        return if n.starts_with("captura de tela") || n.starts_with("screenshot") || n.starts_with("captura") { 0 } else { 3 };
    }
    if [".doc", ".docx", ".txt", ".rtf", ".odt", ".md", ".pages", ".log"].contains(&x) {
        1
    } else if [".mp4", ".mov", ".mkv", ".avi", ".wmv", ".webm", ".m4v", ".flv"].contains(&x) {
        2
    } else if [".mp3", ".wav", ".flac", ".aac", ".m4a", ".ogg", ".wma", ".aif", ".aiff", ".opus"].contains(&x) {
        4
    } else if x == ".pdf" {
        5
    } else if [".xls", ".xlsx", ".csv", ".ods", ".numbers"].contains(&x) {
        6
    } else if [".ppt", ".pptx", ".odp", ".key"].contains(&x) {
        7
    } else {
        8
    }
}
mod center {
pub const PW: f32 = 320.0;
pub const M: f32 = 10.0;
pub const G: f32 = 10.0;
pub const COL: f32 = (PW - 2.0 * M - G) / 2.0;
pub const CONN_H: f32 = 140.0;
pub const BLOCK: f32 = 64.0;
pub const EDIT: f32 = 40.0;
pub const RADIUS: f32 = 18.0;
pub const TILE_R: f32 = 12.0;
}
mod notes {
pub const CARD_W: f32 = 344.0;
pub const PAD_L: f32 = 22.0;
pub const MARGIN_R: f32 = 16.0;
pub const COL_W: f32 = PAD_L + CARD_W + MARGIN_R;
pub const ICON: f32 = 34.0;
pub const ICON_X: f32 = 13.0;
pub const TEXT_X: f32 = ICON_X + ICON + 10.0;
pub const PAD_V: f32 = 11.0;
pub const PAD_R: f32 = 14.0;
pub const TITLE_H: f32 = 17.0;
pub const LINE_H: f32 = 16.0;
pub const MIN_H: f32 = 55.0;
pub const MAX_LINES: i32 = 3;
pub const GAP: f32 = 8.0;
pub const GROUP_GAP: f32 = 10.0;
pub const PEEK: f32 = 7.0;
pub const PEEK_INSET: f32 = 10.0;
pub const HEADER_H: f32 = 26.0;
pub const PILL_H: f32 = 24.0;
pub const CIRCLE: f32 = 24.0;
pub const WIDGET_S: f32 = 164.0;
pub const WIDGET_GAP: f32 = 16.0;
}
mod search {
pub const RADIUS: f32 = 22.0;
pub const PAD: f32 = 12.0;
pub const ROW_H: f32 = 36.0;
pub const HEAD_H: f32 = 28.0;
pub const TILE: f32 = 86.0;
pub const TILE_GAP: f32 = 10.0;
pub const MAX_LIST_H: f32 = 470.0;
pub const CHIPS_H: f32 = 42.0;
}
mod prefs {
pub const SIDE_GAP: f32 = 12.0;
pub const SEARCH_H: f32 = 28.0;
pub const ACCOUNT_H: f32 = 50.0;
pub const PAD: f32 = 20.0;
pub const GROUP_R: f32 = 8.0;
pub const GROUP_GAP: f32 = 11.0;
}
fn near(along:bool,dist:i32,reveal:f32,height:f32,k:f32)->bool {
    let near_edge = along && dist >= 0 && (dist <= 1 || (reveal > 0.5 && dist < ((height + 30.0) * k) as i32));
    near_edge
}
