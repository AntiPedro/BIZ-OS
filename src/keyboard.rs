use crate::system::{input, out};

pub enum Key {
    Enter,
    Backspace,
    Text(char),
}

#[derive(Default)]
pub struct Decoder {
    shift: u8,
    skip: u8,
}

impl Decoder {
    // Translated PS/2 set 1. The same decoder can consume IRQ bytes later.
    pub fn decode(&mut self, code: u8) -> Option<Key> {
        if self.skip > 0 {
            self.skip -= 1;
            return None;
        }
        match code {
            0xe0 => self.skip = 1,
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
                let row = if self.shift == 0 { normal } else { upper };
                return Some(Key::Text(row.as_bytes()[(code - start) as usize] as char));
            }
        }
        None
    }
}
fn ready() -> bool {
    (0..100000).any(|_| input(0x64) & 2 == 0)
}
pub fn init() -> bool {
    // Enable the first PS/2 port and translation, keep its IRQ masked.
    if !ready() {
        return false;
    }
    out(0x64, 0xae);
    if !ready() {
        return false;
    }
    for _ in 0..64 {
        if input(0x64) & 1 == 0 {
            break;
        }
        input(0x60);
    }
    out(0x64, 0x20);
    if !(0..100000).any(|_| input(0x64) & 1 != 0) {
        return false;
    }
    let config = input(0x60);
    if !ready() {
        return false;
    }
    out(0x64, 0x60);
    if !ready() {
        return false;
    }
    out(0x60, (config | 0x40) & !0x11);
    if !ready() {
        return false;
    }
    out(0x60, 0xf4);
    (0..100000).any(|_| input(0x64) & 1 != 0 && input(0x60) == 0xfa)
}
pub fn poll(decoder: &mut Decoder) -> Option<Key> {
    let status = input(0x64);
    if status & 1 == 0 {
        return None;
    }
    let byte = input(0x60);
    if status & 0xe0 != 0 {
        return None;
    }
    decoder.decode(byte)
}
