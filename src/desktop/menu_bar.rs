use super::{
    theme::Theme,
    window_manager::{App, Manager, APPS},
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    ui::{label::label, panel::panel},
};
use alloc::format;

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Controls,
    File(App, i32),
    Apps,
    Window,
}
fn positions(title: &str) -> (i32, i32) {
    let apps = 44 + font::width(Face::MenuBold, title);
    (apps, apps + font::width(Face::Menu, "Uygulamalar") + 16)
}
impl Menu {
    pub fn hit(x: i32, active: Option<App>) -> Option<Self> {
        let (_, window) = positions(active.map_or("Masaüstü", App::title));
        if x < window - 9 {
            Some(Self::Apps)
        } else if let Some(a @ (App::Files | App::Text)) =
            active.filter(|_| (window + 62..window + 130).contains(&x))
        {
            Some(Self::File(a, window + 62))
        } else if active.is_some() && x < window + 62 {
            Some(Self::Window)
        } else {
            None
        }
    }
    pub fn rect(self) -> Rect {
        match self {
            Self::File(a, x) => {
                Rect::new(x, 26, 192, super::files::buttons(a).len() as i32 * 28 + 12)
            }
            Self::Controls => Rect::new(0, 0, 0, 0),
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
    panel(
        c,
        Rect::new(0, 0, w, 26),
        0,
        t.glass,
        if t.light() { 190 } else { 44 },
    );
    let active = wm.active();
    let title = active.map_or("Masaüstü", App::title);
    let (apps, window) = positions(title);
    if let Some(open) = menu {
        let rect = if open == Menu::Controls {
            Rect::new(w - 160, 2, 28, 22)
        } else if let Menu::File(_, x) = open {
            Rect::new(x, 2, 60, 22)
        } else if open == Menu::Apps {
            Rect::new(apps - 7, 2, window - apps - 6, 20)
        } else {
            Rect::new(window - 7, 2, 69, 20)
        };
        c.round(rect, 5, 0xffffff, 55)
    }
    crate::ui::icon::logo(c, 9, 5, t.ink);
    let mut entry = |x, s: &str, face| {
        font::draw(c, x, 4, s, t.ink, face);
    };
    entry(32, title, Face::MenuBold);
    entry(apps, "Uygulamalar", Face::Menu);
    if active.is_some() {
        entry(window, "Pencere", Face::Menu);
    }
    if matches!(active, Some(App::Text | App::Files)) {
        entry(window + 70, "Dosya", Face::Menu);
    }
    let ram = format!("{} MiB boş", free / 1048576);
    entry(w - 202 - font::width(Face::Menu, &ram), &ram, Face::Menu);
    if let Some((h, m, s)) = time {
        let clock = format!("{:02}:{m:02}:{s:02}", (h + 3) % 24);
        // Reserve a common advance for all digits, including narrow ones.
        let digit = (b'0'..=b'9')
            .map(|d| font::width(Face::Menu, char::from(d).encode_utf8(&mut [0; 4])))
            .max()
            .unwrap_or(0);
        let mut x = w - 14 - 6 * digit - 2 * font::width(Face::Menu, ":");
        for ch in clock.chars() {
            let mut bytes = [0; 4];
            let text = ch.encode_utf8(&mut bytes);
            let width = font::width(Face::Menu, text);
            let slot = if ch == ':' { width } else { digit };
            entry(x + (slot - width) / 2, text, Face::Menu);
            x += slot;
        }
    }
    for (i, width) in [16, 16, 11].into_iter().enumerate() {
        c.round(
            Rect::new(w - 187, 7 + 5 * i as i32, width, 2),
            1,
            t.ink,
            223,
        );
    }
    super::search::magnifier(c, w - 117, 11);
    for (dy, dx) in [(7, 3), (14, 10)] {
        c.round(Rect::new(w - 154, dy, 17, 5), 2, t.ink, 240);
        c.round(Rect::new(w - 154 + dx, dy + 1, 3, 3), 1, 0x4d535e, 255);
    }
    if let Some(menu) = menu.filter(|m| *m != Menu::Controls) {
        let r = menu.rect();
        c.shadow(r, 11, 11);
        c.lens(r, 11, t.glass, |_| 0);
        panel(c, r, 11, t.glass, 135);
        let item = |c: &mut Canvas<'_>, i: usize, s: &str| {
            let y = r.y + 12 + i as i32 * 28;
            let left = if menu == Menu::Apps {
                crate::ui::icon::icon(c, APPS[i], Rect::new(r.x + 11, y - 3, 21, 21));
                40
            } else {
                16
            };
            label(c, r.x + left, y, s, t.ink)
        };
        match menu {
            Menu::File(a, _) => {
                for (i, title) in super::files::buttons(a).iter().enumerate() {
                    item(c, i, title)
                }
            }
            Menu::Controls => {}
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
