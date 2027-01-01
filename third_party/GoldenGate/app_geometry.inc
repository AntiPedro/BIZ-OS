// apps/notas/src/main.rs
const TOOLBAR_H: f32 = 52.0;
const TOOL_CY: f32 = 26.0;
const SIDE_ROW_H: f32 = 28.0;
const SIDE_HDR_H: f32 = 30.0;
const SIDE_MIN: f32 = 160.0;
const SIDE_MAX: f32 = 340.0;
const LIST_MIN: f32 = 200.0;
const LIST_MAX: f32 = 480.0;
const EDITOR_MIN: f32 = 300.0;
fn row_h() -> f32 {
    if show_folder_line() {
        68.0
    } else if mac26() {
        57.0
    } else {
        52.0
    }
}
// apps/calendario/src/main.rs
const WEEKHEAD: f32 = 30.0;
const HOUR: f32 = 48.0;
const ALLDAY: f32 = 26.0;
const LEFTCOL: f32 = 56.0;
// apps/lembretes/src/main.rs
const ROW: f32 = 40.0;
const ROW2: f32 = 54.0;
const PADX: f32 = 22.0;
// apps/textedit/src/main.rs
const G_TITLE: f32 = 32.0;
const G_ROW_Y: f32 = 50.0;
const G_RULER0: f32 = 68.0;
const G_RULER1: f32 = 100.0;
