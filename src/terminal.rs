use crate::{graphics::framebuffer::Screen, serial};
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
        }
    }
    pub fn clear(&mut self) {
        self.screen.clear();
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
        self.show(SKY,"  /==\\   Bız OS Kernel v0.4\n  |==<   Copyright © 2026 Bız OS\n  \\==/   Bız Terminal\n\n");
        self.show(MINT, "System initialized successfully.\n");
        self.show(
            WHITE,
            "Type 'help' to see available commands.\nKeyboard: US (PS/2)\n\n",
        );
    }
    pub fn prompt(&mut self) {
        self.show(MINT, "biz@os");
        self.show(SKY, ":~$ ");
        self.ink = GOLD;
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
            self.put(ch)
        }
        Ok(())
    }
}
