use super::{
    theme::Theme,
    window_manager::{App, Manager, APPS},
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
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
            Self::Apps => Rect::new(6, 26, 204, APPS.len() as i32 * 28 + 12),
            Self::Window => Rect::new(180, 26, 202, 96),
        }
    }
    pub fn item(self, x: i32, y: i32) -> Option<usize> {
        let r = self.rect();
        if !r.contains(x, y) || y < r.y + 6 || y >= r.bottom() - 6 {
            return None;
        }
        Some(((y - r.y - 6) / 28) as usize)
    }
}
pub fn draw(
    c: &mut Canvas<'_>,
    wm: &Manager,
    t: Theme,
    menu: Option<Menu>,
    time: Option<(u8, u8, u8)>,
    free: u64,
) {
    let w = c.bounds.w;
    panel(c, Rect::new(0, 0, w, 24), 0, t.glass, 116);
    c.round(Rect::new(0, 23, w, 1), 0, 0xffffff, 36);
    if let Some(open) = menu {
        let rect = if open == Menu::Apps {
            Rect::new(5, 2, 87, 20)
        } else {
            Rect::new(205, 2, 72, 20)
        };
        c.round(rect, 5, 0xffffff, 55)
    }
    logo(c, 12, 4, t.ink);
    font::draw(c, 36, 4, "Bız OS", t.ink, Face::Bold);
    let active = wm.active();
    font::draw(
        c,
        98,
        4,
        active.map_or("Masaüstü", App::title),
        t.ink,
        Face::Bold,
    );
    if active.is_some() {
        label(c, 215, 4, "Pencere", t.ink)
    }
    let ram = format!("{} MiB boş", free / 1048576);
    font::draw(
        c,
        w - 102 - font::width(Face::Small, &ram),
        5,
        &ram,
        t.ink,
        Face::Small,
    );
    if let Some((h, m, s)) = time {
        let clock = format!("{h:02}:{m:02}:{s:02}");
        label(
            c,
            w - 14 - font::width(Face::Body, &clock),
            4,
            &clock,
            t.ink,
        )
    }
    if let Some(menu) = menu {
        let r = menu.rect();
        c.shadow(r, 11, 11);
        panel(c, r, 11, t.ink, 85);
        panel(
            c,
            Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2),
            10,
            t.glass,
            239,
        );
        let item = |c: &mut Canvas<'_>, i: usize, s: &str| {
            label(c, r.x + 16, r.y + 12 + i as i32 * 28, s, t.ink)
        };
        match menu {
            Menu::Apps => {
                for (i, a) in APPS.iter().enumerate() {
                    item(c, i, a.title())
                }
            }
            Menu::Window => {
                for (i, s) in ["Küçült", "Büyüt / Geri al", "Kapat"].iter().enumerate() {
                    item(c, i, s)
                }
            }
        }
    }
}
