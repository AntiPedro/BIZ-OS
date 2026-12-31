use super::canvas::Canvas;

// CI rasterizes Inter and DejaVu Mono at 4x. No font parser or floating
// point is needed at runtime. Advances are stored in quarter pixels.
static DATA: &[u8; 8 * 131 * 4 * 625] = include_bytes!("../../build/type.bin");
static RETINA: &[u8; 8 * 131 * 2 * 48 * 52] = include_bytes!("../../build/retina.bin");
use core::sync::atomic::{AtomicU32, Ordering};
static SPANS: [AtomicU32; 8 * 131 * 4] = [const { AtomicU32::new(0) }; 8 * 131 * 4];
// Preserve even low alpha samples on LCD and high density screens.
// A missing worker result falls back to all rows.
static LCD_ROWS: [AtomicU32; 8 * 131 * 4] = [const { AtomicU32::new(0) }; 8 * 131 * 4];
static HD_ROWS: [AtomicU32; 8 * 131 * 2] = [const { AtomicU32::new(0) }; 8 * 131 * 2];
fn rows(mask: &[u8], stride: usize) -> u32 {
    let lo = mask.iter().position(|&n| n != 0).unwrap_or(mask.len()) / stride;
    let hi = mask
        .iter()
        .rposition(|&n| n != 0)
        .map_or(lo, |n| n / stride + 1);
    ((lo << 8) | hi) as u32
}
fn limits(span: &AtomicU32) -> core::ops::Range<usize> {
    let v = span.load(Ordering::Acquire) as usize;
    if v == 0 {
        0..26
    } else {
        v >> 8..v & 255
    }
}
// Pack the first and last nonempty row. A zero entry always falls back
// to a full glyph scan, including when an AP is delayed.
pub fn prepare(lane: usize, stride: usize) {
    for i in (lane..SPANS.len()).step_by(stride) {
        let mask = &DATA[i * 625 + 1..(i + 1) * 625];
        LCD_ROWS[i].store(rows(mask, 24), Ordering::Release);
        if i.is_multiple_of(2) {
            let j = i / 2;
            HD_ROWS[j].store(
                rows(&RETINA[j * 2496..(j + 1) * 2496], 96),
                Ordering::Release,
            );
        }
        let first = mask.iter().position(|&v| v > 2).unwrap_or(624) / 24;
        let end = mask
            .iter()
            .rposition(|&v| v > 2)
            .map_or(first, |n| n / 24 + 1);
        SPANS[i].store(((first << 8) | end) as u32, Ordering::Release);
    }
}
const EXT: &str = "ÇçĞğİıÖöŞşÜü©âÂîÎûÛéÉèñáàßäÄ•…–‘’“”€";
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
fn index(face: Face, ch: char) -> usize {
    let index = if (' '..='~').contains(&ch) {
        ch as usize - 32
    } else {
        EXT.chars().position(|v| v == ch).map_or(31, |i| 95 + i)
    };
    face as usize * 131 + index
}
fn tile(face: Face, ch: char, phase: usize) -> &'static [u8] {
    let start = (index(face, ch) * 4 + phase) * 625;
    &DATA[start..start + 625]
}
fn positions(face: Face, s: &str) -> impl Iterator<Item = (char, i32, i32)> + '_ {
    static KERN: &[u8; 8 * 131 * 131] = include_bytes!("../../build/kern.bin");
    let mut previous: Option<usize> = None;
    let mut pen = 0i32;
    s.chars().map(move |ch| {
        let next = index(face, ch);
        if let Some(last) = previous {
            let adjustment = KERN[last * 131 + next % 131] as i8;
            pen = pen.saturating_add(i32::from(adjustment)).max(0);
        }
        previous = Some(next);
        let left = pen;
        pen = pen.saturating_add(i32::from(tile(face, ch, 0)[0]));
        (ch, left, pen)
    })
}
pub fn width(face: Face, s: &str) -> i32 {
    positions(face, s)
        .last()
        .map_or(0, |(_, _, end)| end.saturating_add(2) / 4)
}
pub fn mask(face: Face, ch: char, paint: impl FnMut(i32, i32, u8)) {
    coverage(tile(face, ch, 0), paint);
}
fn coverage(glyph: &[u8], mut paint: impl FnMut(i32, i32, u8)) {
    let id = (glyph.as_ptr() as usize - DATA.as_ptr() as usize) / 625;
    let span = SPANS[id].load(Ordering::Acquire) as usize;
    let start = (span >> 8) * 24;
    let end = if span == 0 { 624 } else { (span & 255) * 24 };
    for (j, a) in glyph[1 + start..1 + end].iter().copied().enumerate() {
        let i = start + j;
        if a > 2 {
            paint(i as i32 % 24 - 2, i as i32 / 24 - 2, a)
        }
    }
}
pub fn draw(c: &mut Canvas<'_>, x: i32, y: i32, s: &str, color: u32, face: Face) {
    if y + 26 < c.clip.y || y - 2 >= c.clip.bottom() || x - 2 >= c.clip.right() {
        return;
    }
    if !c.hd && !c.lcd {
        run(c, x, y, s, face, |c, x, y, a| c.blend(x, y, color, a));
        return;
    }
    for (ch, advance, _) in positions(face, s) {
        let left = x + advance / 4;
        if left >= c.clip.right() + 2 {
            break;
        }
        let glyph = tile(face, ch, (advance % 4) as usize);
        if left + 24 >= c.clip.x && y + 26 >= c.clip.y && y < c.clip.bottom() {
            if c.hd {
                let variant = index(face, ch) * 2 + (advance as usize & 1);
                let start = variant * 48 * 52;
                let tex = &RETINA[start..start + 48 * 52];
                let phase = (advance as usize % 4) / 2;
                for row in limits(&HD_ROWS[variant]) {
                    for col in 0..24 {
                        let p = row * 96 + col * 2;
                        let sample = |d: usize| {
                            if col * 2 + d % 48 < phase {
                                0
                            } else {
                                tex[p + d - phase]
                            }
                        };
                        let a = [sample(0), sample(1), sample(48), sample(49)];
                        if a != [0; 4] {
                            c.detail(left + col as i32 - 2, y + row as i32 - 2, color, a);
                        }
                    }
                }
            } else {
                let range = limits(&LCD_ROWS[index(face, ch) * 4 + advance as usize % 4]);
                for i in range.start * 24..range.end * 24 {
                    let v = glyph[i + 1];
                    let prev = if i % 24 == 0 { 0 } else { glyph[i] };
                    let next = if i % 24 == 23 { 0 } else { glyph[i + 2] };
                    if prev | v | next == 0 {
                        continue;
                    }
                    let weighted = |n: u8| ((u16::from(v) * 7 + u16::from(n) + 4) / 8) as u8;
                    c.lcd_pixel(
                        left + i as i32 % 24 - 2,
                        y + i as i32 / 24 - 2,
                        color,
                        [weighted(prev), v, weighted(next)],
                    );
                }
            }
        }
    }
}
pub fn shadowed(c: &mut Canvas<'_>, x: i32, y: i32, s: &str, face: Face) {
    // Spread the shadow across one row to avoid a second hard baseline.
    run(c, x, y, s, face, |c, x, y, a| {
        for (dx, weight) in [(-1, 42u16), (0, 114), (1, 42)] {
            c.blend(x + dx, y + 1, 0, (u16::from(a) * weight / 255) as u8);
        }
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
    for (ch, advance, _) in positions(face, s) {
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
    }
}
