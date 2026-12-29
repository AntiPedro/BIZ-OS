use super::canvas::Canvas;

// CI rasterizes Inter and DejaVu Mono at 4x. No font parser or floating
// point is needed at runtime. Advances are stored in quarter pixels.
const DATA: &[u8; 8 * 109 * 4 * 625] = include_bytes!("../../build/type.bin");
const EXT: &str = "ÇçĞğİıÖöŞşÜü©â";
#[derive(Clone, Copy)]
pub enum Face {
    Body,
    Bold,
    Mono,
    Title,
    Small,
    Menu,
    MenuBold,
    Caption,
}
fn tile(face: Face, ch: char, phase: usize) -> &'static [u8] {
    let index = if (' '..='~').contains(&ch) {
        ch as usize - 32
    } else {
        EXT.chars().position(|v| v == ch).map_or(31, |i| 95 + i)
    };
    let start = ((face as usize * 109 + index) * 4 + phase) * 625;
    &DATA[start..start + 625]
}
pub fn width(face: Face, s: &str) -> i32 {
    (s.chars()
        .map(|ch| i32::from(tile(face, ch, 0)[0]))
        .sum::<i32>()
        + 2)
        / 4
}
pub fn mask(face: Face, ch: char, paint: impl FnMut(i32, i32, u8)) {
    coverage(tile(face, ch, 0), paint);
}
fn coverage(glyph: &[u8], mut paint: impl FnMut(i32, i32, u8)) {
    for (i, a) in glyph[1..].iter().copied().enumerate() {
        if a > 2 {
            paint(i as i32 % 24 - 2, i as i32 / 24 - 2, a)
        }
    }
}
pub fn draw(c: &mut Canvas<'_>, x: i32, y: i32, s: &str, color: u32, face: Face) {
    run(c, x, y, s, face, |c, x, y, a| c.blend(x, y, color, a));
}
pub fn shadowed(c: &mut Canvas<'_>, x: i32, y: i32, s: &str, face: Face) {
    // Combine the 30% half-pixel and 55% one-pixel shadow passes.
    run(c, x, y, s, face, |c, x, y, a| {
        c.blend(x, y + 2, 0, (u16::from(a) * 38 / 255) as u8);
        c.blend(x, y + 1, 0, (u16::from(a) * 158 / 255) as u8);
    });
    draw(c, x, y, s, 0xffffff, face);
}
fn run(
    c: &mut Canvas<'_>,
    x: i32,
    y: i32,
    s: &str,
    face: Face,
    mut paint: impl FnMut(&mut Canvas<'_>, i32, i32, u8),
) {
    let mut advance = 0;
    for ch in s.chars() {
        let glyph = tile(face, ch, (advance % 4) as usize);
        let left = x.saturating_add(advance / 4);
        if left >= c.bounds.w {
            break;
        }
        if left > c.clip.right() + 2 {
            break;
        }
        if left + 24 >= c.clip.x && y + 26 >= c.clip.y && y < c.clip.bottom() + 2 {
            coverage(glyph, |dx, dy, a| {
                paint(c, left.saturating_add(dx), y.saturating_add(dy), a)
            });
        }
        advance += i32::from(glyph[0]);
    }
}
