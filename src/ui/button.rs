use crate::graphics::canvas::{Canvas, Rect};
pub fn controls(r: Rect) -> [Rect; 3] {
    [0, 1, 2].map(|i| Rect::new(r.x + 12 + i * 23, r.y + 10, 15, 15))
}
pub fn draw(c: &mut Canvas<'_>, r: Rect, active: bool) {
    for (i, button) in controls(r).into_iter().enumerate() {
        let color = if active {
            [0xe08078, 0xe2b76e, 0x76c6ac][i]
        } else {
            0x81919f
        };
        c.round(button, 7, color, 255);
        let x = button.x + 4;
        let y = button.y + 4;
        let dark = 0x273649;
        match i {
            0 => {
                c.line((x, y), (x + 6, y + 6), dark);
                c.line((x, y + 6), (x + 6, y), dark)
            }
            1 => c.fill(Rect::new(x, y + 3, 7, 1), dark),
            _ => c.outline(Rect::new(x, y, 7, 7), dark),
        }
    }
}
