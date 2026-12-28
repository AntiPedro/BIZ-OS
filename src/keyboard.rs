pub enum Key {
    LaunchTerminal,
    Escape,
    Search,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Delete,
    Tab,
    Backspace,
    Text(char),
}

#[derive(Default)]
pub struct Decoder {
    shift: u8,
    skip: u8,
    extended: bool,
    caps: bool,
}

impl Decoder {
    // Translated PS/2 set 1. The same decoder can consume IRQ bytes later.
    pub fn decode(&mut self, code: u8) -> Option<Key> {
        if self.skip > 0 {
            self.skip -= 1;
            return None;
        }
        if core::mem::take(&mut self.extended) {
            return match code {
                0x48 => Some(Key::Up),
                0x50 => Some(Key::Down),
                0x4b => Some(Key::Left),
                0x4d => Some(Key::Right),
                0x47 => Some(Key::Home),
                0x4f => Some(Key::End),
                0x53 => Some(Key::Delete),
                0x1c => Some(Key::Enter),
                _ => None,
            };
        }
        match code {
            0xe0 => self.extended = true,
            0x01 => return Some(Key::Escape),
            0x3c => return Some(Key::Search),
            0x3b => return Some(Key::LaunchTerminal),
            0x0f => return Some(Key::Tab),
            0x3a => self.caps = !self.caps,
            0xe1 => self.skip = 5,
            0x2a => self.shift |= 1,
            0x36 => self.shift |= 2,
            0xaa => self.shift &= !1,
            0xb6 => self.shift &= !2,
            0x1c => return Some(Key::Enter),
            0x0e => return Some(Key::Backspace),
            0x39 => return Some(Key::Text(' ')),
            _ => {
                let (start, normal, upper) = match code {
                    2..=13 => (2, "1234567890-=", "!@#$%^&*()_+"),
                    16..=27 => (16, "qwertyuiop[]", "QWERTYUIOP{}"),
                    30..=41 => (30, "asdfghjkl;'\x60", "ASDFGHJKL:\x22~"),
                    43..=53 => (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"),
                    _ => return None,
                };
                let index = (code - start) as usize;
                let letter = normal.as_bytes()[index].is_ascii_alphabetic();
                let shifted = (self.shift != 0) ^ (letter && self.caps);
                let row = if shifted { upper } else { normal };
                return Some(Key::Text(row.as_bytes()[index] as char));
            }
        }
        None
    }
}
