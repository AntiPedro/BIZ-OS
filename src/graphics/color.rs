pub const BACKGROUND: u32 = 0x17191c;
pub const TEXT: u32 = 0xd9dce0;
pub const EDGE: u32 = 0x909aa3;
pub const FILL: u32 = 0x45525c;
pub const ACTIVE: u32 = 0x76918a;
pub fn mix(bg: u32, fg: u32, alpha: u8) -> u32 {
    let a = u32::from(alpha);
    let channel =
        |s: u32| ((((bg >> s) & 255) * (255 - a) + ((fg >> s) & 255) * a + 127) / 255) << s;
    channel(0) | channel(8) | channel(16) | channel(24)
}
