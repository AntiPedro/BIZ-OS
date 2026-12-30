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
pub(super) const HEIGHT: i32 = super::golden::BAR;

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Controls,
    Edit(App, i32),
    View(i32),
    Help(i32),
    File(App, i32),
    Apps,
    Window,
}
fn positions(title: &str) -> (i32, i32) {
    let apps = 44 + font::width(Face::MenuBold, title);
    (
        apps,
        apps + font::width(Face::Menu, "Uygulamalar") + 2 * super::golden::PAD,
    )
}
impl Menu {
    pub fn hit(x: i32, active: Option<App>) -> Option<Self> {
        let (_, window) = positions(active.map_or("Masaüstü", App::title));
        if let Some(a @ (App::Files | App::Text)) = active {
            if (window + 130..window + 193).contains(&x) {
                return Some(Self::Edit(a, window + 130));
            }
        }
        let start = window
            + if matches!(active, Some(App::Files | App::Text)) {
                193
            } else {
                65
            };
        if (start..start + 83).contains(&x) {
            return Some(Self::View(start));
        }
        if (start + 83..start + 146).contains(&x) {
            return Some(Self::Help(start + 83));
        }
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
            Self::Edit(_, x) | Self::View(x) => Rect::new(x, HEIGHT, 170, 124),
            Self::Help(x) => Rect::new(x, HEIGHT, 166, 68),
            Self::File(a, x) => Rect::new(
                x,
                HEIGHT,
                192,
                super::files::buttons(a).len() as i32 * 28 + 12,
            ),
            Self::Controls => Rect::new(0, 0, 0, 0),
            Self::Apps => Rect::new(6, HEIGHT, 204, (APPS.len() as i32 + 4) * 28 + 12),
            Self::Window => Rect::new(180, HEIGHT, 202, 124),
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
) {
    let w = c.bounds.w;
    // Keep menu labels legible over the bright western sky.
    panel(
        c,
        Rect::new(0, 0, w, HEIGHT),
        0,
        t.glass,
        if t.light() { 170 } else { 52 },
    );
    let active = wm.active();
    let title = active.map_or("Masaüstü", App::title);
    let (apps, window) = positions(title);
    if let Some(open) = menu {
        let rect = if open == Menu::Controls {
            Rect::new(w - 160, 4, 28, 22)
        } else if let Menu::File(_, x) | Menu::View(x) | Menu::Help(x) | Menu::Edit(_, x) = open {
            Rect::new(x, 4, 60, 22)
        } else if open == Menu::Apps {
            Rect::new(apps - 7, 5, window - apps - 6, 20)
        } else {
            Rect::new(window - 7, 5, 69, 20)
        };
        c.round(rect, 5, 0xffffff, 55)
    }
    crate::ui::icon::logo(c, 9, 7, t.ink);
    let mut entry = |x, s: &str, face| {
        font::draw(c, x, 6, s, t.ink, face);
    };
    entry(32, title, Face::MenuBold);
    entry(apps, "Uygulamalar", Face::Menu);
    if active.is_some() {
        entry(window, "Pencere", Face::Menu);
    }
    if matches!(active, Some(App::Text | App::Files)) {
        entry(window + 70, "Dosya", Face::Menu);
        entry(window + 136, "Düzen", Face::Menu);
    }

    let start = window
        + if matches!(active, Some(App::Files | App::Text)) {
            193
        } else {
            65
        };
    entry(start + 4, "Görünüm", Face::Menu);
    entry(start + 87, "Yardım", Face::Menu);
    if let Some((h, m, s)) = time {
        if w >= 1000 {
            if let Some((_, month, day)) = crate::system::date() {
                entry(w - 260, &format!("{day:02}.{month:02}"), Face::Menu);
            }
        }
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
            Rect::new(w - 187, 9 + 5 * i as i32, width, 2),
            1,
            t.ink,
            223,
        );
    }
    super::search::magnifier(c, w - 117, 13);
    for (dy, dx) in [(9, 3), (16, 10)] {
        c.round(Rect::new(w - 154, dy, 17, 5), 2, t.ink, 240);
        c.round(Rect::new(w - 154 + dx, dy + 1, 3, 3), 1, 0x4d535e, 255);
    }
    if let Some(menu) = menu.filter(|m| *m != Menu::Controls) {
        let r = menu.rect();
        c.shadow(r, 11, 11);
        c.lens(r, 11, t.glass, |_| 0);
        let alpha = super::golden::MENU_ALPHA[c.opacity as usize];
        panel(c, r, 11, t.glass, alpha);
        let item = |c: &mut Canvas<'_>, i: usize, s: &str| {
            let y = r.y + 12 + i as i32 * 28;
            let left = if menu == Menu::Apps && i < APPS.len() {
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
            Menu::Edit(_, _) => {
                for (i, name) in [
                    "Kes    Ctrl+X",
                    "Kopyala    Ctrl+C",
                    "Yapıştır    Ctrl+V",
                    "Tümünü seç",
                ]
                .iter()
                .enumerate()
                {
                    item(c, i, name);
                }
            }
            Menu::View(_) => {
                for (i, name) in [
                    "Uygulamalar   F5",
                    "Pencereler   F6",
                    "Alan değiştir   F7",
                    "Widget   F8",
                ]
                .iter()
                .enumerate()
                {
                    item(c, i, name);
                }
            }
            Menu::Help(_) => {
                item(c, 0, "Bız OS Hakkında");
                item(c, 1, "Sistem Bilgileri");
            }
            Menu::Controls => {}
            Menu::Apps => {
                for (i, a) in APPS.iter().enumerate() {
                    item(c, i, a.title())
                }
                for (i, title) in [
                    "Tüm uygulamalar    F5",
                    "Pencereler    F6",
                    "Alan değiştir    F7",
                    "Widget    F8",
                ]
                .iter()
                .enumerate()
                {
                    item(c, APPS.len() + i, title);
                }
            }
            Menu::Window => {
                for (i, s) in ["Küçült", "Büyüt / Geri al", "Kapat", "Tam ekran   F11"]
                    .iter()
                    .enumerate()
                {
                    item(c, i, s)
                }
            }
        }
    }
}
