use super::{
    events::choices,
    theme::Theme,
    window_manager::{App, Window},
    Desktop,
};
use crate::{
    graphics::canvas::{Canvas, Rect},
    ui::{button, icon::logo, label::label},
};
use alloc::format;

impl Desktop<'_> {
    pub fn window(&self, c: &mut Canvas<'_>, w: &Window, t: Theme) {
        let r = w.rect;
        let active = self.wm.active() == Some(w.app);
        let x = r.x + 24;
        let y = r.y + 56;
        let content = Rect::new(r.x + 2, r.y + 36, r.w - 4, r.h - 40);
        c.round(
            Rect::new(r.x - 4, r.y + 3, r.w + 8, r.h + 5),
            17,
            0x07101d,
            65,
        );
        c.round(r, 13, if active { t.accent } else { t.ink }, 155);
        c.round(
            Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2),
            12,
            t.glass,
            246,
        );
        c.fill(
            content,
            if w.app == App::Terminal {
                0x101a29
            } else {
                t.glass
            },
        );
        button::draw(c, r, active);
        let name = w.app.title();
        label(
            c,
            r.x + r.w / 2 - name.chars().count() as i32 * 4,
            r.y + 11,
            name,
            t.ink,
        );
        c.clipped(content, |c| match w.app {
            App::Terminal => self.term.paint(c, content, &self.editor),
            App::About => {
                logo(c, x, y, t.accent);
                c.text(x + 32, y, "Bız OS  v0.5", t.ink);
                label(c, x, y + 46, "Bız Desktop", t.accent);
                label(c, x, y + 76, "Rust / x86_64 / UEFI", t.ink);
                label(c, x, y + 110, "© 2026 Bız OS", t.ink);
            }
            App::Info => {
                for (i, s) in [
                    format!("Ekran   {} x {}  /  32 bit", self.bounds.w, self.bounds.h),
                    format!("Bellek  {} MiB", self.ram / 1048576),
                    format!("Boş     {} KiB", self.free / 1024),
                    format!("Heap    {} / 64 KiB", crate::heap::used() / 1024),
                    format!(
                        "Giriş   PS/2 US  /  Fare {}",
                        if self.mouse { "var" } else { "yok" }
                    ),
                ]
                .iter()
                .enumerate()
                {
                    label(c, x, y + i as i32 * 29, s, t.ink)
                }
            }
            App::Settings => {
                label(c, x, y, "Görünüm", t.ink);
                for (i, name) in ["Gün batımı", "Gece"].iter().enumerate() {
                    let b = choices(r, i as i32);
                    c.round(b, 9, if i == self.theme { t.accent } else { t.ink }, 255);
                    label(c, b.x + 18, b.y + 15, name, t.glass);
                }
                label(c, x, y + 124, "Seçim bu oturum için geçerlidir.", t.ink);
            }
        });
    }
}
