use super::{
    theme::Theme,
    window_manager::{App, Manager, APPS},
};
use crate::{
    graphics::canvas::{Canvas, Rect},
    ui::{icon::logo, label::label, panel::panel},
};
use alloc::format;

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Apps,
    Window,
}
impl Menu {
    pub fn rect(self) -> Rect {
        match self {
            Self::Apps => Rect::new(8, 32, 212, APPS.len() as i32 * 30 + 12),
            Self::Window => Rect::new(176, 32, 212, 102),
        }
    }
    pub fn item(self, x: i32, y: i32) -> Option<usize> {
        let r = self.rect();
        if !r.contains(x, y) || y < r.y + 6 || y >= r.bottom() - 6 {
            return None;
        }
        Some(((y - r.y - 6) / 30) as usize)
    }
}
pub fn draw(
    c: &mut Canvas<'_>,
    wm: &Manager,
    theme: Theme,
    menu: Option<Menu>,
    time: Option<(u8, u8, u8)>,
    free: u64,
) {
    let w = c.bounds.w;
    panel(c, Rect::new(0, 0, w, 32), 0, theme.glass, 190);
    logo(c, 12, 6, theme.accent);
    label(c, 42, 9, "Bız OS", theme.ink);
    let active = wm.active();
    label(c, 108, 9, active.map_or("Masaüstü", App::title), theme.ink);
    if active.is_some() {
        label(c, 272, 9, "Pencere", theme.ink)
    }
    label(
        c,
        w - 252,
        9,
        &format!("{} MiB boş", free / 1048576),
        theme.ink,
    );
    if let Some((h, m, s)) = time {
        label(c, w - 84, 9, &format!("{h:02}:{m:02}:{s:02}"), theme.ink)
    }
    if let Some(menu) = menu {
        let r = menu.rect();
        panel(c, r, 11, theme.glass, 245);
        match menu {
            Menu::Apps => {
                for (i, app) in APPS.iter().enumerate() {
                    label(
                        c,
                        r.x + 16,
                        r.y + 14 + 30 * i as i32,
                        app.title(),
                        theme.ink,
                    )
                }
            }
            Menu::Window => {
                for (i, s) in ["Küçült", "Büyüt / Geri al", "Kapat"].iter().enumerate() {
                    label(c, r.x + 16, r.y + 14 + 30 * i as i32, s, theme.ink)
                }
            }
        }
    }
}
