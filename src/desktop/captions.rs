use crate::graphics::{
    canvas::{Canvas, Rect},
    font::{self, Face},
};

fn fit(text: &str, limit: i32) -> usize {
    for (i, ch) in text.char_indices() {
        if font::width(Face::Caption, &text[..i + ch.len_utf8()]) > limit {
            return i;
        }
    }
    text.len()
}

pub(super) fn draw(c: &mut Canvas<'_>, cell: Rect, top: i32, name: &str, selected: bool) {
    let face = Face::Caption;
    let limit = cell.w - 10;
    let mut rest = name;
    c.clipped(cell, |c| {
        for line in 0..2 {
            if rest.is_empty() {
                break;
            }
            let end = fit(rest, limit);
            let truncated;
            let text: &str = if line == 1 && end < rest.len() {
                let n = fit(rest, limit - font::width(face, "..."));
                truncated = alloc::format!("{}...", &rest[..n]);
                &truncated
            } else {
                &rest[..end]
            };
            let w = font::width(face, text);
            let x = cell.x + (cell.w - w) / 2;
            let y = top + line * 18;
            let plate = Rect::new(x - 4, y - 1, w + 8, 18);
            if selected {
                c.round(plate, 4, 0x0a61e0, 255);
                font::draw(c, x, y, text, 0xffffff, face);
            } else if c.bright(plate) {
                font::draw(c, x, y, text, 0x141417, face);
            } else {
                font::shadowed(c, x, y, text, face);
            }
            rest = rest[end..].trim_start();
        }
    });
}
