use crate::system::input;

// The controller is shared. Discard AUX and corrupt bytes here,
// before the keyboard decoder. A future mouse driver can route AUX separately.
pub fn keyboard_byte() -> Option<u8> {
    let status = input(0x64);
    if status & 1 == 0 {
        return None;
    }
    let byte = input(0x60);
    if status & 0xe0 == 0 {
        Some(byte)
    } else {
        None
    }
}
