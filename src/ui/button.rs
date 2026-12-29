use crate::graphics::canvas::{Canvas, Rect};
pub fn controls(r: Rect) -> [Rect; 3] {
    [0, 1, 2].map(|i| Rect::new(r.x + 8 + i * 20, r.y + 8, 16, 16))
}
pub fn draw(c: &mut Canvas<'_>, r: Rect, active: bool) {
    for (i, b) in controls(r).into_iter().enumerate() {
        let ink = if active {
            crate::desktop::golden::LIGHTS[i]
        } else {
            0x77777a
        };
        c.round(Rect::new(b.x + 1, b.y + 1, 14, 14), 7, 0x101113, 110);
        c.round(Rect::new(b.x + 2, b.y + 2, 12, 12), 6, ink, 255);
        c.round(Rect::new(b.x + 5, b.y + 3, 6, 2), 1, 0xffffff, 50);
    }
}
