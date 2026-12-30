use crate::graphics::canvas::{Canvas, Rect};
pub fn controls(r: Rect) -> [Rect; 3] {
    [0, 1, 2].map(|i| Rect::new(r.x + 8 + i * 20, r.y + 8, 16, 16))
}
pub fn draw(c: &mut Canvas<'_>, r: Rect, active: bool, hover: bool) {
    for (i, b) in controls(r).into_iter().enumerate() {
        let ink = if active {
            crate::desktop::golden::LIGHTS[i]
        } else {
            0x77777a
        };
        c.round(Rect::new(b.x + 1, b.y + 1, 14, 14), 7, 0x101113, 110);
        c.round(Rect::new(b.x + 2, b.y + 2, 12, 12), 6, ink, 255);
        c.round(Rect::new(b.x + 5, b.y + 3, 6, 2), 1, 0xffffff, 50);
        if hover {
            let x = b.x + 8;
            let y = b.y + 8;
            let mut line =
                |dx, dy, ex, ey| c.stroke((x + dx, y + dy), (x + ex, y + ey), 1, 0x502b24);
            match i {
                0 => {
                    line(-3, -3, 3, 3);
                    line(-3, 3, 3, -3);
                }
                1 => line(-3, 0, 3, 0),
                _ => {
                    line(-3, 0, 3, 0);
                    line(0, -3, 0, 3);
                }
            }
        }
    }
}
