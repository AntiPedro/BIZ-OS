use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    keyboard::Key,
    vfs::{Id, FILE_BYTES as LIMIT},
};
use alloc::{string::String, vec::Vec};

#[derive(Default)]
pub struct Document {
    pub id: Option<Id>,
    pub body: String,
    pub dirty: bool,
    cursor: usize,
    anchor: Option<usize>,
    pub shift: bool,
    pub ctrl: bool,
    undo: Option<(String, usize)>,
}
impl Document {
    pub fn load(&mut self, id: Id, text: &str) {
        self.undo = None;
        self.anchor = None;
        self.body.clear();
        self.body.push_str(text);
        self.cursor = text.len();
        self.id = Some(id);
        self.dirty = false;
    }
    fn selection(&self) -> core::ops::Range<usize> {
        let a = self.anchor.unwrap_or(self.cursor);
        a.min(self.cursor)..a.max(self.cursor)
    }
    fn replace(&mut self, value: &str) -> bool {
        let range = self.selection();
        if self.body.len() - range.len() + value.len() > LIMIT {
            return false;
        }
        self.undo = Some((self.body.clone(), self.cursor));
        self.cursor = range.start + value.len();
        self.body.replace_range(range, value);
        self.anchor = None;
        self.dirty = true;
        true
    }
    pub fn clipboard(&mut self, key: Key, clip: &mut String) {
        match key {
            Key::SelectAll => {
                self.anchor = Some(0);
                self.cursor = self.body.len();
            }
            Key::Copy | Key::Cut => {
                let range = self.selection();
                if !range.is_empty() {
                    clip.clear();
                    clip.push_str(&self.body[range]);
                    if matches!(key, Key::Cut) {
                        self.replace("");
                    }
                }
            }
            Key::Paste if !clip.is_empty() => {
                self.replace(clip);
            }
            Key::Undo => {
                if let Some((body, cursor)) = self.undo.take() {
                    self.body = body;
                    self.cursor = cursor;
                    self.dirty = true;
                    self.anchor = None;
                }
            }
            _ => {}
        }
    }
    pub fn edit(&mut self, key: Key) -> bool {
        match key {
            Key::Text(ch) => return self.replace(ch.encode_utf8(&mut [0; 4])),
            Key::Enter => return self.replace("\n"),
            Key::Backspace | Key::Delete => {
                if !self.selection().is_empty() {
                    return self.replace("");
                }
                self.undo = Some((self.body.clone(), self.cursor));
                self.anchor = None;
            }
            _ if self.shift => {
                self.anchor.get_or_insert(self.cursor);
            }
            _ => self.anchor = None,
        }
        let before = &self.body[..self.cursor];
        let left = before.char_indices().next_back().map_or(0, |(i, _)| i);
        let right = self.cursor
            + self.body[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        match key {
            Key::Left | Key::Right if self.ctrl => {
                let units: alloc::vec::Vec<_> = self.body.encode_utf16().collect();
                let pos = before.encode_utf16().count() as i32;
                let target = if matches!(key, Key::Left) {
                    prev_word(&units, pos)
                } else {
                    next_word(&units, pos)
                };
                let mut total = 0;
                self.cursor = self
                    .body
                    .char_indices()
                    .find_map(|(i, ch)| {
                        let found = total >= target;
                        total += ch.len_utf16() as i32;
                        found.then_some(i)
                    })
                    .unwrap_or(self.body.len());
            }
            Key::Left => self.cursor = left,
            Key::Right => self.cursor = right,
            Key::Home => self.cursor = before.rfind('\n').map_or(0, |i| i + 1),
            Key::End => {
                self.cursor += self.body[self.cursor..]
                    .find('\n')
                    .unwrap_or(self.body.len() - self.cursor)
            }
            Key::Up | Key::Down => {
                let start = before.rfind('\n').map_or(0, |i| i + 1);
                let col = self.body[start..self.cursor].chars().count();
                let target = if matches!(key, Key::Up) {
                    if start == 0 {
                        return true;
                    }
                    self.body[..start - 1].rfind('\n').map_or(0, |i| i + 1)
                } else {
                    let Some(end) = self.body[self.cursor..].find('\n') else {
                        return true;
                    };
                    self.cursor + end + 1
                };
                self.cursor = target
                    + self.body[target..]
                        .chars()
                        .take_while(|&c| c != '\n')
                        .take(col)
                        .map(char::len_utf8)
                        .sum::<usize>();
            }
            Key::Backspace if left != self.cursor => {
                self.body.remove(left);
                self.cursor = left;
                self.dirty = true
            }
            Key::Delete if right != self.cursor => {
                self.body.remove(self.cursor);
                self.dirty = true
            }
            _ => {}
        }
        true
    }
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect, t: super::theme::Theme) {
        let mut starts: Vec<usize> = Vec::with_capacity(self.body.len() + 1);
        starts.push(0);
        let mut x = 0;
        for (i, ch) in self.body.char_indices() {
            if ch == '\n' {
                starts.push(i + 1);
                x = 0;
                continue;
            }
            let w = font::width(Face::Body, ch.encode_utf8(&mut [0; 4]));
            if x + w > r.w && x > 0 {
                starts.push(i);
                x = 0
            }
            x += w;
        }
        let line = starts.partition_point(|&i| i <= self.cursor) - 1;
        let rows = (r.h / 21).max(1) as usize;
        let first = (line + 1).saturating_sub(rows);
        for (row, &start) in starts.iter().enumerate().skip(first).take(rows) {
            let end = starts.get(row + 1).copied().unwrap_or(self.body.len());
            let s = self.body[start..end].trim_end_matches('\n');
            let y = r.y + 21 * (row - first) as i32;
            let range = self.selection();
            let l = range.start.max(start);
            let h = range.end.min(end);
            if l < h {
                let left = r.x + font::width(Face::Body, &self.body[start..l]);
                c.round(
                    Rect::new(left, y, font::width(Face::Body, &self.body[l..h]), 20),
                    2,
                    0x277bec,
                    200,
                );
            }
            font::draw(c, r.x, y, s, t.ink, Face::Body);
            if row == line {
                let cx = r.x + font::width(Face::Body, &self.body[start..self.cursor]);
                c.round(Rect::new(cx, y, 2, 17), 1, t.accent, 255);
            }
        }
    }
}

include!("../../third_party/GoldenGate/words.rs");
