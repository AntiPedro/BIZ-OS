use super::{
    canvas::{Canvas, Rect},
    font,
};

impl Canvas<'_> {
    pub fn fill(&mut self, area: Rect, color: u32) {
        let r = self.clip.intersect(area);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                self.pixel(x, y, color)
            }
        }
    }

    pub fn outline(&mut self, r: Rect, color: u32) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        self.fill(Rect::new(r.x, r.y, r.w, 1), color);
        self.fill(Rect::new(r.x, r.bottom() - 1, r.w, 1), color);
        self.fill(Rect::new(r.x, r.y, 1, r.h), color);
        self.fill(Rect::new(r.right() - 1, r.y, 1, r.h), color);
    }

    pub fn line(&mut self, a: (i32, i32), b: (i32, i32), color: u32) {
        aa_line(self.clip, a, b, |x, y, alpha| {
            self.blend(x, y, color, alpha)
        });
    }

    pub fn circle(&mut self, cx: i32, cy: i32, radius: u16, color: u32) {
        if radius == 0 {
            self.pixel(cx, cy, color);
            return;
        }
        // Scan only the thin annulus. Wider integer math keeps extreme centers safe.
        let r = i64::from(radius);
        let top = i64::from(cy);
        let left = i64::from(cx);
        for y in
            i64::from(self.clip.y).max(top - r)..=i64::from(self.clip.bottom() - 1).min(top + r)
        {
            let dy2 = (y - top).pow(2);
            let lo = ((r - 1).pow(2) - dy2).max(0).isqrt();
            let hi = ((r + 1).pow(2) - dy2).isqrt();
            for (start, end) in [(left - hi, left - lo.max(1)), (left + lo, left + hi)] {
                for x in
                    start.max(i64::from(self.clip.x))..=end.min(i64::from(self.clip.right() - 1))
                {
                    let distance = (((x - left).pow(2) + dy2) * 65536).isqrt();
                    let alpha = (256 - (distance - r * 256).abs()).clamp(0, 255);
                    self.blend(x as i32, y as i32, color, alpha as u8);
                }
            }
        }
    }

    pub fn text(&mut self, x: i32, y: i32, text: &str, color: u32) {
        font::draw(self, x, y, text, color, font::Face::Title)
    }
}

// Split coverage between neighboring pixels, clipping before iteration.
// Euclidean division also handles descending lines at the viewport edge.
pub(crate) fn aa_line(
    clip: Rect,
    mut a: (i32, i32),
    mut b: (i32, i32),
    mut emit: impl FnMut(i32, i32, u8),
) {
    let steep = a.1.abs_diff(b.1) > a.0.abs_diff(b.0);
    if steep {
        a = (a.1, a.0);
        b = (b.1, b.0);
    }
    if a.0 > b.0 {
        core::mem::swap(&mut a, &mut b);
    }
    let (start, end) = if steep {
        (clip.y, clip.bottom())
    } else {
        (clip.x, clip.right())
    };
    let span = (i128::from(b.0) - i128::from(a.0)).max(1);
    let rise = i128::from(b.1) - i128::from(a.1);
    for x in a.0.max(start)..=b.0.min(end.saturating_sub(1)) {
        let n = (i128::from(x) - i128::from(a.0)) * rise;
        let y = i128::from(a.1) + n.div_euclid(span);
        let frac = ((n.rem_euclid(span) * 255 + span / 2) / span) as u8;
        for (v, alpha) in [(y, 255 - frac), (y + 1, frac)] {
            if alpha == 0 {
                continue;
            }
            let v = v as i32;
            let (px, py) = if steep { (v, x) } else { (x, v) };
            if clip.contains(px, py) {
                emit(px, py, alpha);
            }
        }
    }
}
