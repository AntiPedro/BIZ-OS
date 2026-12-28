use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::{self, Face},
    },
    keyboard::Key,
    vfs::{Id, LIMIT},
};
use alloc::{string::String, vec::Vec};

#[derive(Default)]
pub struct Document {
    pub id: Option<Id>,
    pub body: String,
    pub dirty: bool,
    cursor: usize,
}
impl Document {
    pub fn load(&mut self, id: Id, text: &str) {
        self.body.clear();
        self.body.push_str(text);
        self.cursor = text.len();
        self.id = Some(id);
        self.dirty = false;
    }
    pub fn edit(&mut self, key: Key) -> bool {
        let before = &self.body[..self.cursor];
        let left = before.char_indices().next_back().map_or(0, |(i, _)| i);
        let right = self.cursor
            + self.body[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        match key {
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
            Key::Enter => return self.edit(Key::Text('\n')),
            Key::Text(ch) => {
                if self.body.len() + ch.len_utf8() > LIMIT {
                    return false;
                }
                self.body.insert(self.cursor, ch);
                self.cursor += ch.len_utf8();
                self.dirty = true
            }
            _ => {}
        }
        true
    }
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect) {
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
            font::draw(c, r.x, y, s, 0xf2f3f6, Face::Body);
            if row == line {
                let cx = r.x + font::width(Face::Body, &self.body[start..self.cursor]);
                c.round(Rect::new(cx, y, 2, 17), 1, 0x68acff, 255);
            }
        }
    }
}
