// apps/terminal/src/main.rs
const ANSI: [u32; 16] = [0x000000, 0x990000, 0x00A600, 0x999900, 0x0000B2, 0xB200B2, 0x00A6B2, 0xBFBFBF, 0x666666, 0xE50000, 0x00D900, 0xE5E500, 0x0000FF, 0xE500E5, 0x00E5E5, 0xE5E5E5];
fn palette256(i: u32) -> u32 {
    if i < 16 {
        return ANSI[i as usize];
    }
    if i < 232 {
        let i = i - 16;
        let f = |x: u32| if x > 0 { 55 + x * 40 } else { 0 };
        return (f(i / 36) << 16) | (f((i / 6) % 6) << 8) | f(i % 6);
    }
    let v = 8 + (i - 232) * 10;
    (v << 16) | (v << 8) | v
}
