use super::{
    events::choices,
    theme::Theme,
    window_manager::{App, Window},
    Desktop,
};
use crate::{
    graphics::canvas::{Canvas, Rect},
    ui::{button, label::label},
};
use alloc::format;

impl Desktop<'_> {
    pub fn window(&self, c: &mut Canvas<'_>, w: &Window, t: Theme) {
        let r = w.rect;
        let light = t.light();
        let active = self.wm.front().is_some_and(|front| core::ptr::eq(front, w));
        let x = r.x + 24;
        let y = r.y + 56;
        let content = Rect::new(r.x + 1, r.y + 32, r.w - 2, r.h - 33);
        if !w.is_full() {
            c.shadow(r, 12, if active { 15 } else { 9 });
        } else {
            c.fill(r, t.glass);
        }

        let inner = Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2);
        // The opaque client replaces the middle. Only blend title and borders.
        for band in [
            Rect::new(r.x, r.y, r.w, 32),
            Rect::new(r.x, r.bottom() - 20, r.w, 20),
            Rect::new(r.x, r.y + 32, 1, r.h - 52),
            Rect::new(r.right() - 1, r.y + 32, 1, r.h - 52),
        ] {
            if c.visible(band).w > 0 && c.visible(band).h > 0 {
                c.clipped(band, |c| {
                    c.window_layer(
                        r,
                        &super::golden::OUTER,
                        t.ink,
                        if active { 52 } else { 32 },
                    );
                    c.window_layer(
                        inner,
                        &super::golden::INNER,
                        t.glass,
                        if active { 171 } else { 201 },
                    );
                });
            }
        }
        c.clipped(Rect::new(r.x, r.y, r.w, 32), |c| {
            c.window_layer(
                inner,
                &super::golden::INNER,
                t.ink,
                if active { 10 } else { 4 },
            );
            c.round(
                Rect::new(r.x + 12, r.y + 1, r.w - 24, 1),
                0,
                0xffffff,
                if active { 66 } else { 22 },
            )
        });
        if w.app == App::Folders {
            c.clipped(Rect::new(r.x + 1, r.y + 1, 162, r.h - 2), |c| {
                c.window_layer(
                    inner,
                    &super::golden::INNER,
                    if light { 0xe3eaf4 } else { 0x2d2b2c },
                    255,
                )
            });
        }
        c.clipped(content, |c| {
            c.window_layer(
                inner,
                &super::golden::INNER,
                if w.app == App::Terminal {
                    super::golden::TERM.0
                } else if light && matches!(w.app, App::Folders | App::Launcher) {
                    0xf5f8fc
                } else if matches!(w.app, App::Files | App::Text | App::Folders | App::Launcher) {
                    0x1f1f20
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
            App::Tool(n) => self.draw_tool(c, n, r),
            App::Web => self.files.web.draw(&self.files.fs, c, r, t),
            App::Tasks => self.draw_tasks(c, r, t),
            App::Files | App::Text => self.files.draw(c, w.app, r, t),
            App::Folders | App::Launcher => self.library.draw(c, w.app, r, light),
            App::Clock => {
                let mut baseline = r.y + r.h / 2 - 12;
                if let Some((h, m, s)) = self.time.filter(|_| r.h >= 206) {
                    let center = (r.x + r.w / 2, r.y + r.h / 2);
                    dial(
                        c,
                        center,
                        ((usize::from(h) + 3) % 24, usize::from(m), usize::from(s)),
                    );
                    baseline = center.1 + 60;
                }
                let clock = self.time.map_or_else(
                    || "Saat okunamadı".into(),
                    |(h, m, s)| format!("{:02}:{m:02}:{s:02}", (h + 3) % 24),
                );
                crate::ui::label::center(
                    c,
                    r.x + r.w / 2,
                    baseline,
                    &clock,
                    t.ink,
                    crate::graphics::font::Face::Title,
                );
            }
            App::Photos => {
                if let Some(v) = &self.files.video {
                    v.draw(c, content)
                } else {
                    let header = super::golden::PHOTO_HEADER;
                    c.round(
                        Rect::new(content.x, content.y, content.w, header),
                        0,
                        t.ink,
                        12,
                    );
                    label(
                        c,
                        content.x + 16,
                        content.y + 11,
                        "Arşiv   /   Golden Gate",
                        t.ink,
                    );
                    super::library::picture(
                        c,
                        Rect::new(content.x, content.y + header, content.w, content.h - header),
                    )
                }
            }
            App::Terminal => self.term.paint(c, content, &self.editor),
            App::About => {
                crate::ui::icon::icon(c, App::About, Rect::new(x, y, 54, 54));
                c.text(x + 74, y + 3, "Bız OS  v0.17.0", t.ink);
                label(c, x + 74, y + 30, "Bız Desktop", t.ink);
                label(c, x, y + 76, "Rust / x86_64 / UEFI", t.ink);
                label(c, x, y + 110, "© 2026 Bız OS", t.ink);
            }
            App::Info => {
                for (i, s) in [
                    format!(
                        "Ekran   {} x {}  /  32 bit",
                        c.screen.dimensions().0,
                        c.screen.dimensions().1
                    ),
                    format!("Bellek  {} MiB", self.ram / 1048576),
                    format!("Boş     {} KiB", self.free / 1024),
                    format!("Heap    {} / 1024 KiB", crate::heap::used() / 1024),
                    format!(
                        "Giriş   {}  /  Fare {}",
                        if self.ps2 { "PS/2 US" } else { "COM1" },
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
                label(
                    c,
                    x,
                    y + 180,
                    "F9 Bildirimler    F12 Oturumu kilitle",
                    t.ink,
                );
                use crate::graphics::font::{draw, Face};
                use crate::ui::label::center;
                draw(c, x, y, "Görünüm", t.ink, Face::Bold);
                let (pw, ph) = c.screen.dimensions();
                draw(
                    c,
                    x + 135,
                    y,
                    &format!("{pw} x {ph}  /  UEFI"),
                    t.ink,
                    Face::Small,
                );
                for (i, name) in ["Golden Gate", "Gece"].iter().enumerate() {
                    let b = choices(r, i as i32);
                    let preview = super::theme::THEMES[i];
                    c.round(
                        b,
                        11,
                        if i == self.theme && !self.prefs.dawn && self.prefs.wall.is_none() {
                            t.accent
                        } else {
                            0x494a50
                        },
                        255,
                    );
                    let card = Rect::new(b.x + 2, b.y + 2, b.w - 4, b.h - 4);
                    c.round(card, 9, 0x303136, 255);
                    if i == 0 {
                        super::theme::picture(c, Rect::new(card.x, card.y, card.w, 68));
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
                            crate::desktop::golden::LIGHTS[n as usize],
                            255,
                        );
                    }
                    center(c, b.x + b.w / 2, b.y + 79, name, t.ink, Face::Body);
                }
                c.round(
                    Rect::new(r.x + 22, r.y + 199, 384, 29),
                    9,
                    t.accent,
                    if self.prefs.dawn { 100 } else { 32 },
                );
                label(c, x + 10, r.y + 205, "Şafak   /   4K", t.ink);
            }
        });
    }
}

fn dial(c: &mut Canvas<'_>, (x, y): (i32, i32), (h, m, s): (usize, usize, usize)) {
    use super::golden::*;
    use crate::{graphics::font::Face, ui::label::center};
    let (paper, ink) = if (6..18).contains(&h) {
        (0xffffff, 0)
    } else {
        (0, 0xffffff)
    };
    let face = Rect::new(x - 55, y - 55, 110, 110);
    c.shadow(face, 55, 5);
    c.round(face, 55, paper, 255);
    for ((dx, dy), text) in DIAL.into_iter().zip([
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
    ]) {
        center(c, x + dx, y + dy - 8, text, ink, Face::Small);
    }
    let at = |(a, b): (i32, i32)| (x + a, y + b);
    c.stroke((x, y), at(HOUR[h % 12 * 60 + m]), 3, ink);
    c.stroke((x, y), at(MINUTE[m * 60 + s]), 2, ink);
    c.stroke(at(TAIL[s]), at(SECOND[s]), 1, 0xff9500);
    c.round(Rect::new(x - 3, y - 3, 6, 6), 3, 0xff9500, 255);
    c.round(Rect::new(x - 1, y - 1, 2, 2), 1, paper, 255);
}
