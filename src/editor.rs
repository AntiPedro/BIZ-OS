use crate::keyboard::Key;
use alloc::{collections::VecDeque, string::String};

const COMMANDS: [&str; 47] = [
    "help",
    "clear",
    "about",
    "version",
    "info",
    "memory",
    "echo",
    "time",
    "uptime",
    "colors",
    "reboot",
    "shutdown",
    "panic",
    "graphics",
    "display",
    "mouse",
    "exit",
    "tasks",
    "ps",
    "run",
    "kill",
    "priority",
    "heap",
    "cpus",
    "devices",
    "wc",
    "df",
    "ls",
    "cat",
    "mkdir",
    "write",
    "web",
    "browse",
    "calc",
    "beep",
    "apps",
    "install",
    "sync",
    "whoami",
    "profile",
    "play",
    "video",
    "uninstall",
    "copy",
    "move",
    "trash",
    "restore",
];
const LIMIT: usize = 512;
const HISTORY: usize = 12;

#[derive(Default)]
pub struct Editor {
    pub line: String,
    pub cursor: usize,
    history: VecDeque<String>,
    draft: String,
    depth: usize,
}

impl Editor {
    fn recall(&mut self, older: bool) {
        if older && self.depth < self.history.len() {
            if self.depth == 0 {
                self.draft.clone_from(&self.line);
            }
            self.depth += 1;
        } else if !older && self.depth > 0 {
            self.depth -= 1;
        } else {
            return;
        }
        let source = if self.depth == 0 {
            &self.draft
        } else {
            &self.history[self.history.len() - self.depth]
        };
        self.line.clone_from(source);
        self.cursor = self.line.len();
    }

    fn complete(&mut self) {
        if self.cursor != self.line.len() || self.line.is_empty() {
            return;
        }
        let mut matches = COMMANDS
            .iter()
            .filter(|name| name.starts_with(self.line.as_str()));
        if let (Some(name), None) = (matches.next(), matches.next()) {
            self.line = String::from(*name);
            self.cursor = self.line.len();
        }
    }

    // US key events are ASCII, so cursor offsets are also byte boundaries.
    pub fn handle(&mut self, key: Key) -> Option<String> {
        match key {
            Key::Enter => {
                let line = core::mem::take(&mut self.line);
                if !line.trim().is_empty() && self.history.back() != Some(&line) {
                    if self.history.len() == HISTORY {
                        self.history.pop_front();
                    }
                    self.history.push_back(line.clone());
                }
                self.depth = 0;
                self.cursor = 0;
                self.draft.clear();
                return Some(line);
            }
            Key::Up => self.recall(true),
            Key::Down => self.recall(false),
            Key::Tab => self.complete(),
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(self.line.len()),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.line.len(),
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.line.remove(self.cursor);
            }
            Key::Delete if self.cursor < self.line.len() => {
                self.line.remove(self.cursor);
            }
            Key::Text(ch) if ch.is_ascii() && self.line.len() < LIMIT => {
                self.line.insert(self.cursor, ch);
                self.cursor += 1;
            }
            _ => {}
        }
        None
    }
}
