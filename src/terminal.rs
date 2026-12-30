use crate::{graphics::framebuffer::Screen, serial};
use alloc::collections::VecDeque;
use core::fmt::Write;

pub const SKY: u32 = 0x78ceff;
pub const WHITE: u32 = 0xf0f4fa;
pub const MINT: u32 = 0x67ecc0;
pub const GOLD: u32 = 0xffd37a;
pub const RED: u32 = 0xff747e;

pub struct Terminal<'a> {
    pub screen: &'a Screen,
    x: usize,
    y: usize,
    pub ink: u32,
    origin: usize,
    drawn: usize,
    history: Option<VecDeque<u32>>,
}
impl<'a> Terminal<'a> {
    pub fn new(screen: &'a Screen) -> Self {
        screen.clear();
        Self {
            screen,
            x: 0,
            y: 0,
            ink: WHITE,
            origin: 0,
            drawn: 0,
            history: None,
        }
    }
    pub fn clear(&mut self) {
        if let Some(h) = &mut self.history {
            h.clear()
        } else {
            self.screen.clear();
        }
        self.x = 0;
        self.y = 0;
    }
    fn newline(&mut self) {
        self.x = 0;
        self.y += 1;
        if self.y == self.screen.rows() {
            self.screen.scroll();
            self.y -= 1;
        }
    }
    fn put(&mut self, ch: char) {
        if ch == '\n' {
            self.newline();
            return;
        }
        self.screen.cell(self.x, self.y, ch, self.ink);
        self.x += 1;
        if self.x == self.screen.cols() {
            self.newline()
        }
    }
    pub fn show(&mut self, color: u32, text: &str) {
        self.ink = color;
        let _ = self.write_str(text);
        self.ink = WHITE;
    }
    pub fn banner(&mut self) {
        self.show(SKY,"  /==\\   Bız OS Kernel v0.18.0\n  |==<   Copyright © 2026 Bız OS\n  \\==/   Bız Terminal\n\n");
        self.show(MINT, "System initialized successfully.\n");
        self.show(WHITE, "Type 'help' to see available commands.\n\n");
    }
    pub fn prompt(&mut self) {
        self.show(MINT, "biz@os");
        self.show(SKY, ":~$ ");
        self.ink = GOLD;
        if self.history.is_some() {
            return;
        }
        self.origin = self.y * self.screen.cols() + self.x;
        self.drawn = 0;
        self.redraw("", 0);
    }

    pub fn redraw(&mut self, line: &str, cursor: usize) {
        let cols = self.screen.cols();
        while self.origin + line.len() >= cols * self.screen.rows() {
            self.screen.scroll();
            self.origin -= cols;
        }
        for i in 0..=self.drawn.max(line.len()) {
            let pos = self.origin + i;
            let ch = line.as_bytes().get(i).copied().unwrap_or(b' ') as char;
            let ink = if i == cursor { SKY } else { GOLD };
            let symbol = if i == cursor && ch == ' ' { '_' } else { ch };
            self.screen.cell(pos % cols, pos / cols, symbol, ink);
        }
        self.drawn = line.len();
        self.x = (self.origin + line.len()) % cols;
        self.y = (self.origin + line.len()) / cols;
    }

    pub fn submit(&mut self) {
        if self.history.is_some() {
            self.ink = WHITE;
            return;
        }
        self.screen.cell(self.x, self.y, ' ', 0);
        self.ink = WHITE;
        self.newline();
        serial::send("\n");
    }
}
impl Write for Terminal<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        serial::send(text);
        for ch in text.chars() {
            if self.history.is_some() {
                self.record(ch)
            } else {
                self.put(ch)
            }
        }
        Ok(())
    }
}
impl Terminal<'_> {
    pub fn windowed(&mut self) {
        self.history = Some(VecDeque::with_capacity(2048));
        self.show(SKY, "Bız Terminal  /  v0.18.0\n");
        self.show(WHITE, "Komut listesi için help yazın.\n\n");
        self.prompt();
    }
    fn record(&mut self, ch: char) {
        let palette = [SKY, WHITE, MINT, GOLD, RED];
        let index = palette.iter().position(|&ink| ink == self.ink).unwrap_or(1);
        if let Some(h) = &mut self.history {
            if h.len() == 2048 {
                h.pop_front();
            }
            h.push_back((index as u32) << 24 | ch as u32)
        }
    }
    pub fn commit_line(&mut self, line: &str) {
        for ch in line.chars() {
            self.record(ch)
        }
        self.record('\n');
        self.submit();
        serial::send("\n");
    }
    pub fn paint(
        &self,
        c: &mut crate::graphics::canvas::Canvas<'_>,
        r: crate::graphics::canvas::Rect,
        e: &crate::editor::Editor,
    ) {
        let Some(h) = &self.history else { return };
        let (_, fg, pad_x, pad_y) = crate::desktop::golden::TERM;
        let width = ((r.w - 2 * pad_x) / 8).max(1) as usize;
        let rows = ((r.h - 2 * pad_y) / 18).max(1) as usize;
        let data = || {
            h.iter()
                .copied()
                .chain(e.line.bytes().map(|b| (3 << 24) | u32::from(b)))
                .chain(core::iter::once(32))
        };
        let mut row = 0usize;
        let mut col = 0;
        let mut cursor_row = 0;
        for (i, v) in data().enumerate() {
            if i == h.len() + e.cursor {
                cursor_row = row
            }
            col += 1;
            if v & 0xffffff == 10 || col == width {
                row += 1;
                col = 0
            }
        }
        let top = (cursor_row + 1).saturating_sub(rows);
        row = 0;
        col = 0;
        for (i, v) in data().enumerate() {
            if row >= top + rows {
                break;
            }
            let ch = char::from_u32(v & 0xffffff).unwrap_or('?');
            if ch == '\n' {
                col = 0;
                row += 1;
                continue;
            }
            if row >= top {
                let x = r.x + pad_x + col as i32 * 8;
                let y = r.y + pad_y + (row - top) as i32 * 18;
                let ink = [SKY, fg, MINT, GOLD, RED][(v >> 24) as usize];
                crate::graphics::font::draw(
                    c,
                    x,
                    y,
                    ch.encode_utf8(&mut [0; 4]),
                    ink,
                    crate::graphics::font::Face::Mono,
                );
                if i == h.len() + e.cursor {
                    c.round(crate::graphics::canvas::Rect::new(x, y, 2, 16), 1, SKY, 240)
                }
            }
            col += 1;
            if col == width {
                col = 0;
                row += 1
            }
        }
    }
}
