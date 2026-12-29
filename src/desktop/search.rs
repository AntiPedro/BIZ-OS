use super::window_manager::{App, APPS};
use crate::vfs::{Id, RamFs};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    keyboard::Key,
    ui::icon::icon,
};
use alloc::{string::String, vec::Vec};
#[derive(Clone, Copy)]
pub(super) enum Hit {
    App(App),
    File(Id),
}
struct Entry {
    hit: Hit,
    title: String,
    icon: App,
}

#[derive(Default)]
pub struct Search {
    entries: Vec<Entry>,
    query: String,
    selected: usize,
}

fn fold(ch: char) -> char {
    match ch {
        'â' | 'Â' => 'a',
        'İ' | 'ı' => 'i',
        'Ş' | 'ş' => 's',
        'Ç' | 'ç' => 'c',
        'Ö' | 'ö' => 'o',
        'Ü' | 'ü' => 'u',
        'Ğ' | 'ğ' => 'g',
        _ => ch.to_ascii_lowercase(),
    }
}

pub fn magnifier(c: &mut Canvas<'_>, x: i32, y: i32) {
    c.circle(x, y, 5, 0xffffff);
    c.stroke((x + 4, y + 4), (x + 9, y + 9), 2, 0xffffff);
}

impl Search {
    pub(super) fn new(fs: &RamFs) -> Self {
        let mut entries: Vec<_> = APPS
            .into_iter()
            .chain((0..super::tools::NAMES.len()).map(App::Tool))
            .map(|a| Entry {
                hit: Hit::App(a),
                title: a.title().into(),
                icon: a,
            })
            .collect();
        entries.extend(fs.entries().map(|e| Entry {
            hit: Hit::File(e.id),
            title: e.name.clone(),
            icon: super::files::file_icon(e),
        }));
        for title in [
            "Duvar kâğıdı",
            "Dock ayarları",
            "Fare hızı",
            "Görünüm",
            "Vurgu rengi",
        ] {
            entries.push(Entry {
                hit: Hit::App(App::Settings),
                title: title.into(),
                icon: App::Settings,
            });
        }
        Self {
            entries,
            ..Self::default()
        }
    }
    fn results(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| {
            e.title.char_indices().any(|(start, _)| {
                e.title[start..]
                    .chars()
                    .map(fold)
                    .take(self.query.chars().count())
                    .eq(self.query.chars().map(fold))
            })
        })
    }
    fn visible(&self) -> impl Iterator<Item = &Entry> {
        self.results().skip(self.selected.saturating_sub(7)).take(8)
    }
    pub(super) fn key(&mut self, key: Key) -> Option<Hit> {
        match key {
            Key::Text(ch) if ch.is_ascii() && self.query.len() < 30 => {
                self.query.push(ch);
                self.selected = 0
            }
            Key::Backspace => {
                self.query.pop();
                self.selected = 0
            }
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down | Key::Tab => {
                let count = self.results().count();
                self.selected = (self.selected + 1).min(count.saturating_sub(1))
            }
            Key::Enter => return self.results().nth(self.selected).map(|e| e.hit),
            _ => {}
        }
        None
    }
    pub fn bar(b: Rect) -> Rect {
        let w = (b.w - 32).min(520);
        Rect::new((b.w - w) / 2, (b.h / 7).min(98), w, 52)
    }
    fn row(b: Rect, i: usize) -> Rect {
        let r = Self::bar(b);
        Rect::new(r.x + 8, r.bottom() + 18 + i as i32 * 36, r.w - 16, 36)
    }
    pub(super) fn hit(&self, b: Rect, x: i32, y: i32) -> Option<Hit> {
        self.visible()
            .enumerate()
            .find_map(|(i, a)| Self::row(b, i).contains(x, y).then_some(a.hit))
    }
    pub fn draw(&self, c: &mut Canvas<'_>, t: super::theme::Theme) {
        let bar = Self::bar(c.bounds);
        let count = self.visible().count();
        let list = Rect::new(
            bar.x,
            bar.bottom() + 10,
            bar.w,
            16 + 36 * count.max(1) as i32,
        );
        for r in [bar, list] {
            let visible = c.visible(Rect::new(r.x - 14, r.y - 14, r.w + 28, r.h + 32));
            if visible.w == 0 || visible.h == 0 {
                continue;
            }
            c.shadow(r, 22, 12);
            c.lens(r, 22, t.glass, |_| 0);
            c.round(r, 22, t.glass, 213);
        }
        magnifier(c, bar.x + 23, bar.y + 24);
        let x = bar.x + 46;
        let y = bar.y + 17;
        let empty = self.query.is_empty();
        font::draw(
            c,
            x,
            y,
            if empty {
                "Bız Search   Uygulama, dosya veya ayar ara"
            } else {
                &self.query
            },
            if empty {
                crate::graphics::color::mix(t.ink, t.glass, 75)
            } else {
                t.ink
            },
            Face::Bold,
        );
        let caret = x + font::width(Face::Bold, &self.query);
        c.round(Rect::new(caret - 2, y - 1, 2, 19), 1, 0x429aff, 255);
        if count == 0 {
            font::draw(
                c,
                list.x + 22,
                list.y + 18,
                "Sonuç bulunamadı",
                t.ink,
                Face::Body,
            )
        }
        for (i, a) in self.visible().enumerate() {
            let r = Self::row(c.bounds, i);
            if i == self.selected.min(7) {
                c.round(r, 9, 0x087afa, 238)
            }
            icon(c, a.icon, Rect::new(r.x + 10, r.y + 6, 26, 26));
            font::draw(
                c,
                r.x + 48,
                r.y + 11,
                &a.title,
                if i == self.selected.min(7) {
                    0xffffff
                } else {
                    t.ink
                },
                Face::Body,
            );
            if i == self.selected.min(7) {
                font::draw(c, r.right() - 67, r.y + 11, "Enter", 0xe3eeff, Face::Small)
            }
        }
    }
}
