use super::theme::Theme;
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    keyboard::Key,
    tools,
    vfs::{RamFs, Vfs},
};
use alloc::{collections::VecDeque, string::String, vec::Vec};

#[derive(Default)]
pub(super) struct Browser {
    current: Page,
    inactive: Vec<Page>,
    selected: usize,
    favorite: Option<String>,
}
impl Browser {
    pub fn visit(&mut self, fs: &RamFs, path: &str) {
        self.current.visit(fs, path);
    }
    pub fn wheel(&mut self, up: bool) {
        self.current.wheel(up);
    }
    fn switch(&mut self, index: usize) {
        if index > self.inactive.len() || index == self.selected {
            return;
        }
        let page = self
            .inactive
            .remove(index - usize::from(index > self.selected));
        self.inactive
            .insert(self.selected, core::mem::replace(&mut self.current, page));
        self.selected = index;
        crate::serial::send("WEB TAB SWITCH\n");
    }
    fn new_tab(&mut self) {
        if self.inactive.len() < 5 {
            self.inactive.push(Page::default());
            self.switch(self.inactive.len());
        }
    }
    pub fn key(&mut self, fs: &RamFs, key: Key) {
        match key {
            Key::New => self.new_tab(),
            Key::Save if !self.current.loaded.is_empty() => {
                self.favorite = Some(self.current.loaded.clone())
            }
            Key::Open => {
                if let Some(url) = self.favorite.clone() {
                    self.visit(fs, &url);
                }
            }
            _ => self.current.key(fs, key),
        }
    }
    fn tab(r: Rect, i: usize) -> Rect {
        Rect::new(r.x + 12 + i as i32 * 78, r.bottom() - 36, 74, 27)
    }
    pub fn click(&mut self, fs: &RamFs, r: Rect, x: i32, y: i32) {
        if y < r.bottom() - 42 {
            self.current.click(fs, r, x, y);
            return;
        }
        for i in 0..=self.inactive.len() {
            if Self::tab(r, i).contains(x, y) {
                self.switch(i);
                return;
            }
        }
        if Self::tab(r, 6).contains(x, y) {
            self.new_tab();
        }
        if Self::tab(r, 7).contains(x, y) && !self.inactive.is_empty() {
            self.selected = self.selected.min(self.inactive.len() - 1);
            self.current = self.inactive.remove(self.selected);
        }
        if Self::tab(r, 8).contains(x, y) {
            self.key(fs, Key::Open);
        }
    }
    pub fn draw(&self, fs: &RamFs, c: &mut Canvas<'_>, r: Rect, t: Theme) {
        let page = Rect::new(r.x, r.y, r.w, r.h - 42);
        c.clipped(page, |c| self.current.draw(fs, c, page, t));
        for i in 0..9 {
            let name = match i {
                6 if self.inactive.len() < 5 => "+".into(),
                7 if !self.inactive.is_empty() => "Kapat".into(),
                8 if self.favorite.is_some() => "Favori".into(),
                _ if i <= self.inactive.len() => alloc::format!("Sekme {}", i + 1),
                _ => continue,
            };
            let tab = Self::tab(r, i);
            c.round(tab, 13, t.ink, if i == self.selected { 48 } else { 14 });
            crate::ui::label::center(c, tab.x + 37, tab.y + 5, &name, t.ink, Face::Small);
        }
    }
}
#[derive(Default)]
struct Page {
    address: String,
    loaded: String,
    body: String,
    links: Vec<String>,
    back: VecDeque<String>,
    forward: VecDeque<String>,
    color: Option<u32>,
    scroll: usize,
    rows: core::cell::Cell<usize>,
}
impl Page {
    fn load(&mut self, fs: &RamFs, path: &str) {
        self.scroll = 0;
        self.rows.set(0);
        self.loaded = path.into();
        self.address = path.into();
        self.links.clear();
        self.color = None;
        self.body.clear();
        if path.is_empty() {
            return;
        }
        if path.contains("://") || path.starts_with("www.") {
            self.body =
                "Çevrimdışı mod. İnternet adresleri açılamıyor.\nYerel bir HTML dosyası seçin."
                    .into();
            return;
        }
        let Some(page) = tools::lookup(fs, path)
            .and_then(|id| fs.open(id, false).ok())
            .and_then(|h| fs.read(h).ok())
            .and_then(|bytes| core::str::from_utf8(bytes).ok())
        else {
            self.body = "Yerel belge açılamadı.".into();
            return;
        };
        self.body = tools::document(page, path, &mut self.links);
        if !self.links.is_empty() {
            crate::serial::send("WEB LINKS READY\n");
        }
        if let Some((css, _)) = page
            .split_once("<style>")
            .and_then(|(_, s)| s.split_once("</style>"))
        {
            for rule in css.split('}') {
                let Some((name, props)) = rule.split_once('{') else {
                    continue;
                };
                if name.trim() != "body" {
                    continue;
                }
                for prop in props.split(';') {
                    let Some(("color", value)) = prop.trim().split_once(':') else {
                        continue;
                    };
                    if let Some(hex) = value.trim().strip_prefix('#').filter(|v| v.len() == 6) {
                        self.color = u32::from_str_radix(hex, 16).ok();
                    }
                }
            }
        }
        crate::serial::send("WEB PAGE LOADED\n");
    }
    pub fn visit(&mut self, fs: &RamFs, path: &str) {
        if path.len() > 2048 {
            return;
        }
        if !self.loaded.is_empty() && self.loaded != path {
            self.forward.clear();
            if self.back.len() == 12 {
                self.back.pop_front();
            }
            self.back.push_back(self.loaded.clone());
        }
        self.load(fs, path);
    }
    fn previous(&mut self, fs: &RamFs) {
        if let Some(path) = self.back.pop_back() {
            self.forward.push_back(self.loaded.clone());
            self.load(fs, &path)
        }
    }
    fn next(&mut self, fs: &RamFs) {
        if let Some(path) = self.forward.pop_back() {
            if !self.loaded.is_empty() {
                self.back.push_back(self.loaded.clone());
            }
            self.load(fs, &path)
        }
    }
    pub fn key(&mut self, fs: &RamFs, key: Key) {
        match key {
            Key::Enter => self.visit(fs, &self.address.clone()),
            Key::Backspace => {
                self.address.pop();
            }
            Key::SelectAll => self.address.clear(),
            Key::Text(ch) if self.address.len() < 2048 => self.address.push(ch),
            Key::Left => self.previous(fs),
            Key::Right => self.next(fs),
            Key::Tab if !self.links.is_empty() => {
                let index = self
                    .links
                    .iter()
                    .position(|link| *link == self.address)
                    .map_or(0, |i| (i + 1) % self.links.len());
                self.address = self.links[index].clone();
            }
            Key::Up => self.scroll = self.scroll.saturating_sub(1),
            Key::Down => self.scroll = (self.scroll + 1).min(self.rows.get().saturating_sub(1)),
            _ => {}
        }
    }
    fn pages(fs: &RamFs) -> impl Iterator<Item = String> + '_ {
        fs.entries()
            .filter(|e| !e.directory && (e.name.ends_with(".html") || e.name.ends_with(".htm")))
            .filter_map(|e| fs.path(e.id).ok())
    }
    pub fn wheel(&mut self, up: bool) {
        self.scroll = if up {
            self.scroll.saturating_sub(3)
        } else {
            (self.scroll + 3).min(self.rows.get().saturating_sub(1))
        };
    }
    pub fn click(&mut self, fs: &RamFs, r: Rect, x: i32, y: i32) {
        if self.loaded.is_empty() && y >= r.y + 165 && x >= r.x + 18 && x < r.right() - 18 {
            if let Some(path) = Self::pages(fs).nth(((y - r.y - 165) / 32) as usize + self.scroll) {
                self.visit(fs, &path)
            }
            return;
        }
        if Rect::new(r.x + 12, r.y + 43, 56, 30).contains(x, y) {
            self.previous(fs)
        } else if Rect::new(r.x + 68, r.y + 43, 54, 30).contains(x, y) {
            self.next(fs)
        } else if Rect::new(r.right() - 70, r.y + 43, 58, 30).contains(x, y) {
            self.visit(fs, &self.address.clone())
        } else if x >= r.right() - 164 && y >= r.y + 115 {
            if let Some(path) = self.links.get(((y - r.y - 115) / 28) as usize).cloned() {
                self.visit(fs, &path)
            }
        }
    }
    pub fn draw(&self, fs: &RamFs, c: &mut Canvas<'_>, r: Rect, t: Theme) {
        let [left, top, width, height] =
            super::golden::FIELD[r.w.clamp(0, 2048) as usize].map(i32::from);
        let bar = Rect::new(
            r.x + left + (r.w - 2048).max(0) / 2,
            r.y + 32 + top,
            width,
            height,
        );
        c.round(
            Rect::new(r.x + 1, r.y + 31 + super::golden::TOOLBAR, r.w - 2, 1),
            0,
            0,
            if t.light() { 26 } else { 128 },
        );
        c.round(bar, height / 2, t.ink, 20);
        c.round(
            Rect::new(r.x + 12, bar.y, 110, height),
            height / 2,
            t.ink,
            16,
        );
        c.round(
            Rect::new(r.right() - 70, bar.y, 58, height),
            height / 2,
            t.ink,
            16,
        );
        font::draw(c, r.x + 20, r.y + 50, "Geri", t.ink, Face::Bold);
        font::draw(c, r.x + 72, r.y + 50, "İleri", t.ink, Face::Bold);
        font::draw(c, r.right() - 54, r.y + 50, "Git", t.ink, Face::Bold);
        c.clipped(bar, |c| {
            let text = if self.address.is_empty() {
                "Yerel dosya yolu"
            } else {
                &self.address
            };
            let start = (bar.right() - 12 - font::width(Face::Body, text)).min(bar.x + 10);
            font::draw(c, start, bar.y + 10, text, t.ink, Face::Body);
            let caret = start + font::width(Face::Body, text) + 2;
            c.round(Rect::new(caret, bar.y + 9, 1, 18), 0, t.accent, 230);
        });
        if self.loaded.is_empty() {
            font::draw(c, r.x + 20, r.y + 94, "Bız Web", t.ink, Face::Title);
            font::draw(
                c,
                r.x + 20,
                r.y + 128,
                "Çevrimdışı  /  Yerel HTML belgeleri",
                t.ink,
                Face::Body,
            );
            let count = Self::pages(fs).count();
            self.rows.set(count);
            if count == 0 {
                font::draw(
                    c,
                    r.x + 20,
                    r.y + 168,
                    "Bız Text ile bir .html dosyası kaydedin.",
                    t.ink,
                    Face::Body,
                );
            }
            for (i, path) in Self::pages(fs).skip(self.scroll).enumerate() {
                let row = Rect::new(r.x + 18, r.y + 165 + 32 * i as i32, r.w - 36, 30);
                if row.y >= r.bottom() {
                    break;
                }
                c.round(row, 8, t.ink, 14);
                c.clipped(row, |c| {
                    font::draw(c, row.x + 10, row.y + 7, &path, t.ink, Face::Body)
                });
            }
            return;
        }
        let sidebar = if self.links.is_empty() { 0 } else { 158 };
        let pane = Rect::new(r.x + 18, r.y + 92, r.w - 36 - sidebar, r.h - 112);
        c.clipped(pane, |c| {
            let mut row = 0;
            for line in self.body.lines() {
                let mut x = pane.x;
                for ch in line.chars() {
                    let mut buf = [0; 4];
                    let s = ch.encode_utf8(&mut buf);
                    let width = font::width(Face::Body, s);
                    if x + width > pane.right() {
                        x = pane.x;
                        row += 1
                    }
                    let y = pane.y + (row as i32 - self.scroll as i32) * 21;
                    if y < pane.y || y >= pane.bottom() {
                        x += width;
                        continue;
                    }
                    font::draw(c, x, y, s, self.color.unwrap_or(t.ink), Face::Body);
                    x += width;
                }
                row += 1;
            }
            self.rows.set(row);
        });
        if self.links.is_empty() {
            return;
        }
        font::draw(
            c,
            r.right() - 160,
            r.y + 89,
            "Bağlantılar",
            t.ink,
            Face::Bold,
        );
        for (i, path) in self.links.iter().enumerate() {
            let area = Rect::new(r.right() - 164, r.y + 115 + i as i32 * 28, 150, 27);
            c.clipped(area, |c| {
                font::draw(c, area.x + 4, area.y + 5, path, t.ink, Face::Small)
            });
        }
    }
}
