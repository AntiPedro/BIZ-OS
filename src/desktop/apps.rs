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
        let active = self.wm.front().is_some_and(|front| core::ptr::eq(front, w));
        let x = r.x + 24;
        let y = r.y + 56;
        let content = Rect::new(r.x + 1, r.y + 32, r.w - 2, r.h - 33);
        c.shadow(r, 12, if active { 15 } else { 9 });
        c.round(r, 12, t.ink, if active { 110 } else { 60 });
        let inner = Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2);
        c.round(inner, 11, t.glass, 248);
        if w.app == App::Folders {
            c.clipped(Rect::new(r.x + 1, r.y + 1, 162, r.h - 2), |c| {
                c.round(inner, 11, 0x2d2b2c, 255)
            });
        }
        c.clipped(content, |c| {
            c.round(
                inner,
                11,
                if w.app == App::Terminal {
                    0x18181a
                } else if matches!(w.app, App::Files | App::Text | App::Folders | App::Launcher) {
                    0x202126
                } else {
                    t.glass
                },
                255,
            )
        });
        if w.app != App::Folders {
            c.round(Rect::new(r.x + 1, r.y + 31, r.w - 2, 1), 0, 0x494749, 90);
        }
        button::draw(c, r, active);
        crate::ui::label::center(
            c,
            r.x + r.w / 2,
            r.y + 8,
            w.app.title(),
            t.ink,
            crate::graphics::font::Face::Bold,
        );
        c.clipped(content, |c| match w.app {
            App::Tasks => self.draw_tasks(c, r, t),
            App::Files | App::Text => self.files.draw(c, w.app, r),
            App::Folders | App::Launcher => self.library.draw(c, w.app, r),
            App::Clock => {
                let clock = self.time.map_or_else(
                    || "Saat okunamadı".into(),
                    |(h, m, s)| format!("{:02}:{m:02}:{s:02}", (h + 3) % 24),
                );
                crate::ui::label::center(
                    c,
                    r.x + r.w / 2,
                    r.y + r.h / 2 - 12,
                    &clock,
                    t.ink,
                    crate::graphics::font::Face::Title,
                );
            }
            App::Photos => super::library::picture(c, content),
            App::Terminal => self.term.paint(c, content, &self.editor),
            App::About => {
                logo(c, x, y, t.accent);
                c.text(x + 32, y, "Bız OS  v0.8", t.ink);
                label(c, x, y + 46, "Bız Desktop", t.accent);
                label(c, x, y + 76, "Rust / x86_64 / UEFI", t.ink);
                label(c, x, y + 110, "© 2026 Bız OS", t.ink);
            }
            App::Info => {
                for (i, s) in [
                    format!("Ekran   {} x {}  /  32 bit", self.bounds.w, self.bounds.h),
                    format!("Bellek  {} MiB", self.ram / 1048576),
                    format!("Boş     {} KiB", self.free / 1024),
                    format!("Heap    {} / 1024 KiB", crate::heap::used() / 1024),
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
                self.draw_preferences(c, r, t);
                use crate::graphics::font::{draw, Face};
                use crate::ui::label::center;
                draw(c, x, y, "Görünüm", t.ink, Face::Bold);
                for (i, name) in ["Golden Gate", "Gece"].iter().enumerate() {
                    let b = choices(r, i as i32);
                    let preview = super::theme::THEMES[i];
                    c.round(
                        b,
                        11,
                        if i == self.theme { t.accent } else { 0x494a50 },
                        255,
                    );
                    let card = Rect::new(b.x + 2, b.y + 2, b.w - 4, b.h - 4);
                    c.round(card, 9, 0x303136, 255);
                    if i == 0 {
                        for row in 0..68 {
                            for col in 0..card.w {
                                let pixel = (row * 941 / 68) * 1672 + col * 1672 / card.w;
                                c.pixel(
                                    card.x + col,
                                    card.y + row,
                                    super::theme::photo(pixel as usize),
                                );
                            }
                        }
                    } else {
                        for row in 0..68 {
                            let ink = if row < 46 {
                                super::theme::mix(
                                    preview.sky,
                                    preview.horizon,
                                    (row * 255 / 46) as u32,
                                )
                            } else {
                                super::theme::mix(
                                    preview.horizon,
                                    preview.sea,
                                    ((row - 46) * 11) as u32,
                                )
                            };
                            c.clipped(Rect::new(card.x, card.y + row, card.w, 1), |c| {
                                c.round(card, 9, ink, 255)
                            });
                        }
                        c.round(Rect::new(b.x + 38, b.y + 22, 17, 17), 8, preview.sun, 255);
                    }
                    c.round(Rect::new(b.x + 76, b.y + 13, 84, 46), 6, preview.glass, 230);
                    for n in 0..3 {
                        c.round(
                            Rect::new(b.x + 82 + n * 7, b.y + 18, 4, 4),
                            2,
                            [0xff605c, 0xffbd44, 0x32c84c][n as usize],
                            255,
                        );
                    }
                    center(c, b.x + b.w / 2, b.y + 79, name, t.ink, Face::Body);
                }
                draw(
                    c,
                    x,
                    y + 154,
                    "Seçim bu oturum için geçerlidir.",
                    0xc2c5ce,
                    Face::Small,
                );
            }
        });
    }
}
