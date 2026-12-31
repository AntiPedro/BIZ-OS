use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    ui::label::center,
    vfs::RamFs,
};
use alloc::{format, string::String, vec, vec::Vec};
const W: i32 = 200;
const H: i32 = 110;
const PALETTE: [u32; 7] = [
    0x142238, 0x2866d2, 0x008964, 0xc83853, 0xffac20, 0x854ab6, 0xffffff,
];
#[derive(Default)]
pub(super) struct Paint {
    pixels: Vec<u32>,
    before: Vec<u32>,
    color: usize,
    last: Option<(i32, i32)>,
}
fn paper(r: Rect) -> (Rect, i32) {
    let s = ((r.w - 24) / W).min((r.h - 168) / H).max(1);
    (
        Rect::new(r.x + (r.w - W * s) / 2, r.y + 88, W * s, H * s),
        s,
    )
}
fn swatch(r: Rect, i: usize) -> Rect {
    Rect::new(r.x + r.w / 2 - 118 + 34 * i as i32, r.y + 51, 26, 26)
}
impl Paint {
    fn begin(&mut self) {
        if self.pixels.is_empty() {
            self.pixels = vec![0xffffff; (W * H) as usize];
        }
        self.before.clone_from(&self.pixels);
    }
    pub fn clear(&mut self) {
        self.begin();
        self.pixels.fill(0xffffff);
        self.release();
    }
    pub fn undo(&mut self) {
        if !self.before.is_empty() {
            core::mem::swap(&mut self.before, &mut self.pixels);
        }
        self.release();
    }
    pub fn release(&mut self) {
        self.last = None;
    }
    pub fn drawing(&self) -> bool {
        self.last.is_some()
    }
    pub fn press(&mut self, r: Rect, x: i32, y: i32) {
        if let Some(i) = (0..PALETTE.len()).find(|&i| swatch(r, i).contains(x, y)) {
            self.color = i;
            return;
        }
        let (a, s) = paper(r);
        if a.contains(x, y) {
            self.begin();
            self.last = Some(((x - a.x) / s, (y - a.y) / s));
            let _ = self.drag(r, x, y);
        }
    }
    pub fn drag(&mut self, r: Rect, x: i32, y: i32) -> Option<Rect> {
        let (a, s) = paper(r);
        let (u, v) = self.last?;
        let x = ((x - a.x) / s).clamp(0, W - 1);
        let y = ((y - a.y) / s).clamp(0, H - 1);
        let ink = PALETTE[self.color];
        crate::graphics::aa_line(Rect::new(0, 0, W, H), (u, v), (x, y), |px, py, alpha| {
            let dest = &mut self.pixels[(py * W + px) as usize];
            *dest = crate::graphics::color::mix(*dest, ink, alpha);
        });
        self.last = Some((x, y));
        Some(Rect::new(
            a.x + u.min(x) * s,
            a.y + v.min(y) * s,
            ((x - u).abs() + 1) * s,
            ((y - v).abs() + 1) * s,
        ))
    }
    pub fn save(&self, fs: &mut RamFs) -> Option<String> {
        let name = format!("cizim-{}.ppm", crate::timer::ticks());
        let mut bytes = format!("P6\n{W} {H}\n255\n").into_bytes();
        bytes.reserve_exact((W * H * 3) as usize);
        for i in 0..(W * H) as usize {
            let rgb = self.pixels.get(i).copied().unwrap_or(0xffffff);
            bytes.extend_from_slice(&rgb.to_be_bytes()[1..]);
        }
        super::utilities::save(fs, &name, &bytes)?;
        Some(name)
    }
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect, ink: u32) {
        let (a, s) = paper(r);
        for (i, color) in PALETTE.iter().enumerate() {
            let b = swatch(r, i);
            if i == self.color {
                c.round(b.pad(3), 10, ink, 255);
            }
            c.round(b, 8, *color, 255);
        }
        c.fill(a, 0xffffff);
        for (i, &color) in self.pixels.iter().enumerate() {
            if color != 0xffffff {
                let i = i as i32;
                c.fill(Rect::new(a.x + i % W * s, a.y + i / W * s, s, s), color);
            }
        }
        center(
            c,
            r.x + r.w / 2,
            r.bottom() - 60,
            "Enter  Kaydet     Z  Geri al     Backspace  Temizle",
            ink,
            Face::Small,
        );
    }
}
#[cfg(feature = "scheduler-tests")]
pub(super) fn check() {
    use crate::vfs::{Vfs, ROOT};
    let clip = Rect::new(0, 0, 3, 3);
    let mut coverage = [0u8; 9];
    crate::graphics::aa_line(clip, (2, 0), (0, 1), |x, y, a| {
        coverage[(3 * y + x) as usize] = a
    });
    assert_eq!(coverage, [0, 127, 255, 255, 128, 0, 0, 0, 0]);
    let mut count = 0;
    crate::graphics::aa_line(clip, (1, i32::MIN), (1, i32::MAX), |x, y, a| {
        assert_eq!((x, y, a), (1, count, 255));
        count += 1;
    });
    assert_eq!(count, 3);
    crate::serial::send("AA COVERAGE OK\n");
    let mut paint = Paint::default();
    let r = Rect::new(0, 0, 510, 438);
    let (a, _) = paper(r);
    paint.press(r, a.x, a.y);
    let _ = paint.drag(r, a.right() + 100, a.bottom() + 100);
    assert_eq!(paint.pixels.last(), Some(&PALETTE[0]));
    paint.clear();
    paint.undo();
    let mut fs = RamFs::default();
    paint.save(&mut fs).unwrap();
    let id = fs.list(ROOT).next().unwrap().id;
    let (w, h, data) = super::preferences::ppm(&fs, id).unwrap();
    assert_eq!((w, h), (W as usize, H as usize));
    assert_eq!(&data[..3], &PALETTE[0].to_be_bytes()[1..]);
    crate::serial::send("PAINT ROUNDTRIP OK\n");
}
