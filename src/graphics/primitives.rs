use super::{
    canvas::{Canvas, Rect},
    font,
};

impl Canvas<'_> {
    pub fn fill(&mut self, area: Rect, color: u32) {
        let r = self.bounds.intersect(area);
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

    pub fn line(&mut self, mut a: (i32, i32), mut b: (i32, i32), color: u32) {
        // Restrict the major axis before interpolation, even for extreme endpoints.
        let steep = a.1.abs_diff(b.1) > a.0.abs_diff(b.0);
        if steep {
            a = (a.1, a.0);
            b = (b.1, b.0)
        }
        if a.0 > b.0 {
            core::mem::swap(&mut a, &mut b)
        }
        let limit = if steep { self.bounds.h } else { self.bounds.w };
        let dx = (i128::from(b.0) - i128::from(a.0)).max(1);
        let dy = i128::from(b.1) - i128::from(a.1);
        for x in a.0.max(0)..=b.0.min(limit - 1) {
            let y = (i128::from(a.1) + (i128::from(x) - i128::from(a.0)) * dy / dx) as i32;
            if steep {
                self.pixel(y, x, color)
            } else {
                self.pixel(x, y, color)
            }
        }
    }

    pub fn circle(&mut self, cx: i32, cy: i32, radius: u16, color: u32) {
        let (mut x, mut y) = (i32::from(radius), 0);
        let mut error = 1 - x;
        while x >= y {
            for (dx, dy) in [
                (x, y),
                (y, x),
                (-y, x),
                (-x, y),
                (-x, -y),
                (-y, -x),
                (y, -x),
                (x, -y),
            ] {
                self.pixel(cx.saturating_add(dx), cy.saturating_add(dy), color);
            }
            y += 1;
            if error < 0 {
                error += 2 * y + 1
            } else {
                x -= 1;
                error += 2 * (y - x) + 1
            }
        }
    }

    pub fn text(&mut self, mut x: i32, y: i32, text: &str, color: u32) {
        for ch in text.chars() {
            if x >= self.bounds.w {
                break;
            }
            for (column, bits) in font::glyph(ch).into_iter().enumerate() {
                for row in 0..10 {
                    if bits & (1 << row) != 0 {
                        self.fill(
                            Rect::new(
                                x.saturating_add(column as i32 * 2),
                                y.saturating_add(row * 2),
                                2,
                                2,
                            ),
                            color,
                        );
                    }
                }
            }
            x = x.saturating_add(12);
        }
    }
}
