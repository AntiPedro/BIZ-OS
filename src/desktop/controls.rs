use super::{theme::Theme, window_manager::App, Desktop};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    ui::{icon::icon, label::center},
};
use alloc::format;

// A shared layout keeps the glass surfaces and their click targets aligned.
fn tiles(width: i32) -> [Rect; 7] {
    let x = width - 324;
    let tile = |col, row, span| Rect::new(x + 78 * col, 38 + 78 * row, 78 * span - 10, 68);
    [
        tile(0, 0, 2),
        tile(2, 0, 2),
        tile(0, 1, 1),
        tile(1, 1, 1),
        tile(2, 1, 1),
        tile(3, 1, 1),
        tile(0, 2, 4),
    ]
}
const SHORTCUTS: [App; 4] = [App::Clock, App::Folders, App::Terminal, App::Settings];

impl Desktop<'_> {
    pub(super) fn control_click(&mut self, x: i32, y: i32) {
        let Some(i) = tiles(self.bounds.w).iter().position(|r| r.contains(x, y)) else {
            return;
        };
        if i < 2 {
            self.theme = i;
            self.prefs.dawn = false;
            self.prefs.wall = None;
            self.recache = true;
        } else {
            let app = SHORTCUTS.get(i - 2).copied().unwrap_or(App::Info);
            self.wm.launch(app, self.bounds)
        }
    }
    pub(super) fn controls(&self, c: &mut Canvas<'_>, t: Theme) {
        for (i, r) in tiles(self.bounds.w).into_iter().enumerate() {
            let visible = c.visible(Rect::new(r.x - 12, r.y - 12, r.w + 24, r.h + 26));
            if visible.w == 0 || visible.h == 0 {
                continue;
            }
            let radius = if r.w == r.h { 34 } else { 24 };
            c.shadow(r, radius, 8);
            c.lens(r, radius, t.glass, |_| 0);
            c.round(r, radius, t.glass, 127);
            c.round(
                r,
                radius,
                0xffffff,
                super::golden::GLASS_TILE[usize::from(t.light())],
            );
            let x = r.x + r.w / 2;
            match i {
                0 | 1 => {
                    if self.theme == i {
                        c.round(r, radius, 0x167bfe, 185)
                    }
                    let (name, light) = if i == 0 {
                        ("Golden Gate", 0xffcc69)
                    } else {
                        ("Gece", 0xe2e8ff)
                    };
                    c.round(Rect::new(x - 10, r.y + 10, 20, 20), 10, light, 255);
                    if i == 1 {
                        c.round(Rect::new(x - 3, r.y + 7, 17, 17), 9, t.glass, 255)
                    }
                    center(c, x, r.y + 38, name, t.ink, Face::Bold)
                }
                2..=5 => icon(c, SHORTCUTS[i - 2], Rect::new(x - 19, r.y + 15, 38, 38)),
                _ => {
                    let info = format!(
                        "{} x {}    /    {} MiB boş",
                        self.bounds.w,
                        self.bounds.h,
                        self.free / 1048576
                    );
                    center(c, x, r.y + 12, "Sistem Bilgileri", t.ink, Face::Bold);
                    center(c, x, r.y + 36, &info, t.ink, Face::Small)
                }
            }
        }
    }
}
