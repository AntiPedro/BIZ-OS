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
    address: String,
    loaded: String,
    body: String,
    links: Vec<String>,
    back: VecDeque<String>,
    scroll: usize,
    rows: core::cell::Cell<usize>,
}
impl Browser {
    fn load(&mut self, fs: &RamFs, path: &str) {
        self.scroll = 0;
        self.loaded = path.into();
        self.address = path.into();
        self.links.clear();
        let Some(page) = tools::lookup(fs, path)
            .and_then(|id| fs.open(id, false).ok())
            .and_then(|h| fs.read(h).ok())
            .and_then(|bytes| core::str::from_utf8(bytes).ok())
        else {
            self.body = "Yerel belge açılamadı.".into();
            return;
        };
        self.body = tools::render(page);
        for link in self
            .body
            .split('[')
            .skip(1)
            .filter_map(|s| s.split_once(']'))
            .map(|p| p.0)
            .filter(|p| p.starts_with('/') && p.len() <= 256)
            .take(8)
        {
            self.links.push(link.into());
        }
        crate::serial::send("WEB PAGE LOADED\n");
    }
    pub fn visit(&mut self, fs: &RamFs, path: &str) {
        if path.len() > 2048 {
            return;
        }
        if !self.loaded.is_empty() && self.loaded != path {
            if self.back.len() == 12 {
                self.back.pop_front();
            }
            self.back.push_back(self.loaded.clone());
        }
        self.load(fs, path);
    }
    fn previous(&mut self, fs: &RamFs) {
        if let Some(path) = self.back.pop_back() {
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
            Key::Up => self.scroll = self.scroll.saturating_sub(1),
            Key::Down => self.scroll = (self.scroll + 1).min(self.rows.get().saturating_sub(1)),
            _ => {}
        }
    }
    pub fn click(&mut self, fs: &RamFs, r: Rect, x: i32, y: i32) {
        if Rect::new(r.x + 12, r.y + 43, 56, 30).contains(x, y) {
            self.previous(fs)
        } else if Rect::new(r.right() - 70, r.y + 43, 58, 30).contains(x, y) {
            self.visit(fs, &self.address.clone())
        } else if x >= r.right() - 164 && y >= r.y + 115 {
            if let Some(path) = self.links.get(((y - r.y - 115) / 28) as usize).cloned() {
                self.visit(fs, &path)
            }
        }
    }
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect, t: Theme) {
        let bar = Rect::new(r.x + 70, r.y + 43, r.w - 142, 30);
        c.round(bar, 9, t.ink, 20);
        font::draw(c, r.x + 20, r.y + 50, "Geri", t.ink, Face::Bold);
        font::draw(c, r.right() - 54, r.y + 50, "Git", t.ink, Face::Bold);
        c.clipped(bar, |c| {
            font::draw(c, bar.x + 8, bar.y + 7, &self.address, t.ink, Face::Body)
        });
        let pane = Rect::new(r.x + 18, r.y + 92, r.w - 194, r.h - 112);
        c.clipped(pane, |c| {
            if self.loaded.is_empty() {
                font::draw(
                    c,
                    pane.x,
                    pane.y,
                    "Yerel HTML belgesinin yolunu yazın.",
                    t.ink,
                    Face::Body,
                );
            }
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
                    font::draw(c, x, y, s, t.ink, Face::Body);
                    x += width;
                }
                row += 1;
            }
            self.rows.set(row);
        });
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
