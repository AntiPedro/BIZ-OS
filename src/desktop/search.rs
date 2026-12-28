use super::window_manager::{App, APPS};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    keyboard::Key,
    ui::icon::icon,
};
use alloc::string::String;

#[derive(Default)]
pub struct Search {
    query: String,
    selected: usize,
}

fn fold(ch: char) -> char {
    match ch {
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
    fn results(&self) -> impl Iterator<Item = App> + '_ {
        APPS.into_iter().filter(|app| {
            let name = app.title();
            name.char_indices().any(|(start, _)| {
                name[start..]
                    .chars()
                    .map(fold)
                    .take(self.query.len())
                    .eq(self.query.chars().map(fold))
            })
        })
    }
    pub fn key(&mut self, key: Key) -> Option<App> {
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
            Key::Enter => return self.results().nth(self.selected),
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
        Rect::new(r.x + 8, r.bottom() + 18 + i as i32 * 38, r.w - 16, 38)
    }
    pub fn hit(&self, b: Rect, x: i32, y: i32) -> Option<App> {
        self.results()
            .enumerate()
            .find_map(|(i, a)| Self::row(b, i).contains(x, y).then_some(a))
    }
    pub fn draw(&self, c: &mut Canvas<'_>) {
        let bar = Self::bar(c.bounds);
        let count = self.results().count();
        let list = Rect::new(
            bar.x,
            bar.bottom() + 10,
            bar.w,
            16 + 38 * count.max(1) as i32,
        );
        for r in [bar, list] {
            let visible = c.visible(Rect::new(r.x - 14, r.y - 14, r.w + 28, r.h + 32));
            if visible.w == 0 || visible.h == 0 {
                continue;
            }
            c.shadow(r, 16, 12);
            c.lens(r, 16, 0x191a1e, |_| 0);
            c.round(r, 16, 0x191a1e, 213);
        }
        magnifier(c, bar.x + 23, bar.y + 24);
        let x = bar.x + 46;
        let y = bar.y + 17;
        let empty = self.query.is_empty();
        font::draw(
            c,
            x,
            y,
            if empty { "Uygulama ara" } else { &self.query },
            if empty { 0xaaaaae } else { 0xffffff },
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
                0xbdbdc2,
                Face::Body,
            )
        }
        for (i, a) in self.results().enumerate() {
            let r = Self::row(c.bounds, i);
            if i == self.selected {
                c.round(r, 9, 0x087afa, 238)
            }
            icon(c, a, Rect::new(r.x + 10, r.y + 6, 26, 26));
            font::draw(c, r.x + 48, r.y + 11, a.title(), 0xffffff, Face::Body);
            if i == self.selected {
                font::draw(c, r.right() - 67, r.y + 11, "Enter", 0xe3eeff, Face::Small)
            }
        }
    }
}
