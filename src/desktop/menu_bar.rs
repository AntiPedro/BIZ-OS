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
fn positions(title: &str) -> (i32, i32) {
    let apps = 48 + font::width(Face::Bold, title);
    (apps, apps + font::width(Face::Body, "Uygulamalar") + 20)
}
impl Menu {
    pub fn hit(x: i32, active: Option<App>) -> Option<Self> {
        let (_, window) = positions(active.map_or("Masaüstü", App::title));
        if x < window - 9 {
            Some(Self::Apps)
        } else if active.is_some() && x < window + 62 {
            Some(Self::Window)
        } else {
            None
        }
    }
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
    // Tint the cached, blurred sky lightly. Text contrast comes from a
    // narrow shadow rather than a solid strip across the wallpaper.
    panel(c, Rect::new(0, 0, w, 24), 0, t.glass, 46);
    let active = wm.active();
    let title = active.map_or("Masaüstü", App::title);
    let (apps, window) = positions(title);
    if let Some(open) = menu {
        let rect = if open == Menu::Apps {
            Rect::new(apps - 7, 2, window - apps - 6, 20)
        } else {
            Rect::new(window - 7, 2, 69, 20)
        };
        c.round(rect, 5, 0xffffff, 55)
    }
    logo(c, 10, 4, t.ink);
    let mut entry = |x, s: &str, face| {
        font::draw(c, x, 5, s, 0x44546a, face);
        font::draw(c, x, 4, s, t.ink, face);
    };
    entry(32, title, Face::Bold);
    entry(apps, "Uygulamalar", Face::Body);
    if active.is_some() {
        entry(window, "Pencere", Face::Body);
    }
    let ram = format!("{} MiB boş", free / 1048576);
    entry(w - 96 - font::width(Face::Small, &ram), &ram, Face::Small);
    if let Some((h, m, s)) = time {
        let clock = format!("{h:02}:{m:02}:{s:02}");
        entry(w - 14 - font::width(Face::Body, &clock), &clock, Face::Body)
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
