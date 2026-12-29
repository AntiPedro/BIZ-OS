use super::canvas::Canvas;

// CI rasterizes Inter and DejaVu Mono at 4x. No font parser or floating
// point is needed at runtime. Advances are stored in quarter pixels.
const DATA: &[u8; 5 * 109 * 625] = include_bytes!("../../build/type.bin");
const EXT: &str = "ÇçĞğİıÖöŞşÜü©â";
#[derive(Clone, Copy)]
pub enum Face {
    Body,
    Bold,
    Mono,
    Title,
    Small,
}
fn tile(face: Face, ch: char) -> &'static [u8] {
    let index = if (' '..='~').contains(&ch) {
        ch as usize - 32
    } else {
        EXT.chars().position(|v| v == ch).map_or(31, |i| 95 + i)
    };
    let start = (face as usize * 109 + index) * 625;
    &DATA[start..start + 625]
}
pub fn width(face: Face, s: &str) -> i32 {
    (s.chars()
        .map(|ch| i32::from(tile(face, ch)[0]))
        .sum::<i32>()
        + 2)
        / 4
}
pub fn mask(face: Face, ch: char, mut paint: impl FnMut(i32, i32, u8)) {
    for (i, a) in tile(face, ch)[1..].iter().copied().enumerate() {
        if a > 2 {
            paint(i as i32 % 24 - 2, i as i32 / 24 - 2, a)
        }
    }
}
pub fn draw(c: &mut Canvas<'_>, x: i32, y: i32, s: &str, color: u32, face: Face) {
    let mut advance = 0;
    for ch in s.chars() {
        let left = x.saturating_add((advance + 2) / 4);
        if left >= c.bounds.w {
            break;
        }
        if left > c.clip.right() + 2 {
            break;
        }
        if left + 24 >= c.clip.x && y + 26 >= c.clip.y && y < c.clip.bottom() + 2 {
            mask(face, ch, |dx, dy, a| {
                c.blend(left.saturating_add(dx), y.saturating_add(dy), color, a)
            });
        }
        advance += i32::from(tile(face, ch)[0]);
    }
}
