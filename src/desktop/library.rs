use super::{
    theme,
    window_manager::{App, APPS},
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    ui::{
        icon::icon,
        label::{center, label},
    },
};

#[derive(Default)]
pub struct Library {
    section: usize,
    grid: bool,
    selection: [usize; 2],
}
const SECTIONS: [&str; 3] = ["Uygulamalar", "Masaüstü", "Resimler"];
const TEXT: u32 = 0xf5f5f7;
const MUTED: u32 = 0xaaa9ad;

fn sidebar(r: Rect, i: usize) -> Rect {
    Rect::new(r.x + 10, r.y + 70 + i as i32 * 34, 144, 30)
}
fn switch(r: Rect, i: i32) -> Rect {
    Rect::new(r.right() - 98 + i * 44, r.y + 40, 42, 26)
}

impl Library {
    // These are immutable in-kernel entries. No host paths or storage devices.
    fn entries(&self, app: App) -> &'static [App] {
        if app == App::Launcher {
            return &[
                App::Folders,
                App::Terminal,
                App::Clock,
                App::Photos,
                App::Info,
                App::Settings,
                App::About,
                App::Files,
                App::Text,
                App::Tasks,
            ];
        }
        match self.section {
            1 => &[App::Folders, App::Launcher],
            2 => &[App::Photos],
            _ => &APPS,
        }
    }
    pub fn key(&mut self, app: App, key: crate::keyboard::Key) -> Option<App> {
        use crate::keyboard::Key;
        let entries = self.entries(app);
        let stride = if app == App::Launcher || self.grid {
            4
        } else {
            1
        };
        let current = &mut self.selection[usize::from(app == App::Launcher)];
        let last = entries.len().saturating_sub(1);
        match key {
            Key::Left => *current = current.saturating_sub(1),
            Key::Up => *current = current.saturating_sub(stride),
            Key::Right | Key::Tab => *current = (*current + 1).min(last),
            Key::Down => *current = (*current + stride).min(last),
            Key::Home => *current = 0,
            Key::End => *current = last,
            Key::Enter => return entries.get(*current).copied(),
            _ => {}
        }
        None
    }
    fn cell(&self, app: App, r: Rect, index: usize) -> Rect {
        let i = index as i32;
        if app == App::Launcher {
            let w = (r.w - 48) / 4;
            Rect::new(r.x + 24 + i % 4 * w, r.y + 76 + i / 4 * 116, w, 112)
        } else if self.grid {
            let w = (r.w - 190) / 4;
            Rect::new(r.x + 176 + i % 4 * w, r.y + 90 + i / 4 * 112, w, 98)
        } else {
            Rect::new(r.x + 174, r.y + 80 + i * 32, r.w - 186, 32)
        }
    }
    pub fn click(&mut self, app: App, r: Rect, x: i32, y: i32) -> Option<App> {
        if app == App::Folders {
            for i in 0..SECTIONS.len() {
                if sidebar(r, i).contains(x, y) {
                    self.section = i;
                    self.selection[0] = 0;
                    return None;
                }
            }
            for i in 0..2 {
                if switch(r, i).contains(x, y) {
                    self.grid = i == 1;
                    return None;
                }
            }
        }
        let entries = self.entries(app);
        let index = (0..entries.len()).find(|&i| self.cell(app, r, i).contains(x, y))?;
        self.selection[usize::from(app == App::Launcher)] = index;
        Some(entries[index])
    }
    pub fn draw(&self, c: &mut Canvas<'_>, app: App, r: Rect) {
        let folders = app == App::Folders;
        if folders {
            c.round(
                Rect::new(r.x + 1, r.y + 32, 162, r.h - 33),
                10,
                0x2d2b2c,
                255,
            );
            font::draw(c, r.x + 19, r.y + 46, "Favoriler", MUTED, Face::Small);
            for (i, name) in SECTIONS.iter().enumerate() {
                let b = sidebar(r, i);
                if i == self.section {
                    c.round(b, 7, 0x494747, 255)
                }
                c.round(Rect::new(b.x + 9, b.y + 9, 8, 5), 2, 0x42acff, 255);
                c.round(Rect::new(b.x + 9, b.y + 11, 15, 11), 2, 0x269dff, 255);
                label(c, b.x + 32, b.y + 7, name, TEXT);
            }
            font::draw(
                c,
                r.x + 184,
                r.y + 46,
                SECTIONS[self.section],
                TEXT,
                Face::Bold,
            );
            for i in 0..2 {
                let b = switch(r, i);
                c.round(
                    b,
                    13,
                    if self.grid == (i == 1) {
                        0x525253
                    } else {
                        0x333334
                    },
                    255,
                );
                if i == 0 {
                    for j in 0..3 {
                        c.round(Rect::new(b.x + 13, b.y + 7 + j * 5, 16, 2), 1, TEXT, 235)
                    }
                } else {
                    for j in 0..4 {
                        c.round(
                            Rect::new(b.x + 14 + j % 2 * 8, b.y + 6 + j / 2 * 8, 6, 6),
                            2,
                            TEXT,
                            240,
                        )
                    }
                }
            }
            c.round(
                Rect::new(r.x + 164, r.y + 75, r.w - 165, 1),
                0,
                0x444445,
                180,
            );
            center(
                c,
                r.x + (r.w + 164) / 2,
                r.bottom() - 26,
                "Bız OS   /   Salt okunur",
                MUTED,
                Face::Small,
            );
        }
        for (i, &a) in self.entries(app).iter().enumerate() {
            let b = self.cell(app, r, i);
            let image = folders && self.section == 2;
            let name = if image { "Golden Gate" } else { a.title() };
            if folders && !self.grid {
                if self.selection[0] == i {
                    c.round(b, 6, 0x087cff, 255)
                } else if i % 2 == 1 {
                    c.round(b, 6, 0xffffff, 10)
                }
                if image {
                    picture(c, Rect::new(b.x + 8, b.y + 5, 32, 26))
                } else {
                    icon(c, a, Rect::new(b.x + 10, b.y + 3, 26, 26))
                }
                label(c, b.x + 50, b.y + 10, name, TEXT);
                label(
                    c,
                    b.right() - 126,
                    b.y + 10,
                    if image { "Görsel" } else { "Uygulama" },
                    if self.selection[0] == i { TEXT } else { MUTED },
                );
            } else {
                let side = if folders { 54 } else { 72 };
                let x = b.x + b.w / 2;
                let tile = Rect::new(x - side / 2, b.y + 4, side, side);
                if self.selection[usize::from(!folders)] == i {
                    let width = font::width(Face::Small, name) + 16;
                    c.round(
                        Rect::new(x - width / 2, b.y + side + 10, width, 22),
                        7,
                        0x087cff,
                        255,
                    );
                }
                if image {
                    picture(c, tile)
                } else {
                    icon(c, a, tile)
                }
                center(c, x, b.y + side + 14, name, TEXT, Face::Small);
            }
        }
    }
}

pub fn picture(c: &mut Canvas<'_>, r: Rect) {
    let w = r.w.min(r.h * 1672 / 941);
    let h = w * 941 / 1672;
    let dest = Rect::new(r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, w, h);
    let visible = c.visible(dest);
    for y in visible.y - dest.y..visible.bottom() - dest.y {
        for x in visible.x - dest.x..visible.right() - dest.x {
            let index = (y * 941 / h) * 1672 + x * 1672 / w;
            c.pixel(dest.x + x, dest.y + y, theme::photo(index as usize));
        }
    }
}
