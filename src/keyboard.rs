#[derive(Clone, Copy)]
pub enum Key {
    Shell(u8),
    Lock,
    Notices,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Switch,
    Close,
    Full,
    Find,
    Address,
    Second,
    LaunchTerminal,
    Escape,
    Save,
    New,
    Open,
    Rename,
    Protect,
    Layout,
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
    pub shift: u8,
    alt: bool,
    skip: u8,
    extended: bool,
    caps: bool,
    pub ctrl: bool,
    pub turkish: bool,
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
            0x1d => self.ctrl = true,
            0x9d => self.ctrl = false,
            0x38 => self.alt = true,
            0xb8 => self.alt = false,
            0x0f if self.alt => return Some(Key::Switch),
            0x3e if self.alt => return Some(Key::Close),
            0x58 => return Some(Key::Lock),
            0x3f..=0x42 => return Some(Key::Shell(code - 0x3f)),
            0x43 => return Some(Key::Notices),
            0x57 => return Some(Key::Full),
            0x39 if self.ctrl => return Some(Key::Search),
            0x1e if self.ctrl => return Some(Key::SelectAll),
            0x2e if self.ctrl => return Some(Key::Copy),
            0x2d if self.ctrl => return Some(Key::Cut),
            0x2f if self.ctrl => return Some(Key::Paste),
            0x2c if self.ctrl => return Some(Key::Undo),
            0x21 if self.ctrl => return Some(Key::Find),
            0x26 if self.ctrl => return Some(Key::Address),
            0x11 if self.ctrl => return Some(Key::Second),
            0x1f if self.ctrl => return Some(Key::Save),
            0x31 if self.ctrl => return Some(Key::New),
            0x18 if self.ctrl => return Some(Key::Open),
            0x3e => return Some(Key::Protect),
            0x3d => return Some(Key::Rename),
            0x44 => return Some(Key::Layout),
            0x01 => return Some(Key::Escape),
            0x3c => return Some(Key::Rename),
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
                if self.turkish {
                    let pair = match code {
                        23 => Some(('ı', 'I')),
                        26 => Some(('ğ', 'Ğ')),
                        27 => Some(('ü', 'Ü')),
                        39 => Some(('ş', 'Ş')),
                        40 => Some(('i', 'İ')),
                        51 => Some(('ö', 'Ö')),
                        52 => Some(('ç', 'Ç')),
                        _ => None,
                    };
                    if let Some((small, big)) = pair {
                        return Some(Key::Text(if (self.shift != 0) ^ self.caps {
                            big
                        } else {
                            small
                        }));
                    }
                }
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
