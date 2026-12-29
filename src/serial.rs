use crate::system::{input, out};
use core::fmt::{self, Write};
const COM: u16 = 0x3f8;
pub fn init() {
    for (offset, value) in [(1, 0), (3, 0x80), (0, 1), (1, 0), (3, 3), (2, 7), (4, 3)] {
        out(COM + offset, value)
    }
}
pub fn available() -> bool {
    let status = input(COM + 5);
    status != 0xff && status & 1 != 0
}
pub fn send(text: &str) {
    for byte in text.bytes() {
        if !(0..10000).any(|_| input(COM + 5) & 0x20 != 0) {
            return;
        }
        out(COM, byte);
    }
}
pub struct Log;
impl Write for Log {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        send(s);
        Ok(())
    }
}
