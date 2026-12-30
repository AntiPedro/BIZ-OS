use super::{golden, text::Document, workspace::View, Desktop};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    keyboard::Key,
    ui::label::center,
    vfs::{Vfs, ROOT},
};
use alloc::{
    format,
    string::{String, ToString},
};
pub(super) const NAMES: [&str; 9] = [
    "Hesap Makinesi",
    "Takvim",
    "Notlar",
    "Müzik",
    "Dinamik Duvar",
    "Hatırlatıcılar",
    "Arşiv",
    "Ekran Alıntısı",
    "Bız Çizim",
];
const KEYS: &[u8] = b"C<%/789*456-123+0N^=";
#[derive(Default)]
pub(super) struct Tools {
    expression: String,
    offset: i32,
    note: Document,
    pub(super) status: [String; NAMES.len()],
    pub(super) paint: super::paint::Paint,
    pub(super) extra: super::utilities::Utilities,
}
pub(crate) fn symbol(c: &mut Canvas<'_>, n: usize, a: Rect) {
    if n < 4 {
        crate::ui::icon::paint(c, 16 + n, a);
    } else if n >= 5 {
        c.round(
            a,
            a.w / 4,
            [0x246abb, 0x946937, 0x5a438a, 0x177d76][n - 5],
            255,
        );
        center(
            c,
            a.x + a.w / 2,
            a.y + a.h / 2 - 9,
            ["R", "BZ", "P6", "Ç"][n - 5],
            0xffffff,
            Face::Bold,
        );
    } else {
        crate::ui::icon::icon(c, super::window_manager::App::Photos, a);
    }
}
fn key_box(a: Rect, i: usize) -> Rect {
    let (x, y) = golden::KEYS[i];
    Rect::new(a.x + a.w / 2 - 115 + x - 24, a.y + y - 24, 48, 48)
}
#[cfg(feature = "scheduler-tests")]
pub(crate) fn check_calculator() {
    super::utilities::check();
    super::paint::check();
    super::image::check();
    assert_eq!(calculate("9-2"), Some(7));
    assert_eq!(calculate("7*-6"), Some(-42));
    assert_eq!(calculate("9/0"), None);
    assert_eq!(calculate("2^63"), None);
    assert_eq!(calculate("9223372036854775807+1"), None);
    crate::serial::send("CALC CHECK OK\n");
}
fn calculate(expr: &str) -> Option<i64> {
    let (i, op) = expr
        .char_indices()
        .skip(1)
        .find(|(_, c)| !c.is_ascii_digit())?;
    let x = expr[..i].parse::<i64>().ok()?;
    let y = expr.get(i + 1..)?.parse::<i64>().ok()?;
    match op {
        '+' => x.checked_add(y),
        '-' => x.checked_sub(y),
        '*' => x.checked_mul(y),
        '/' => x.checked_div(y),
        '%' => x.checked_rem(y),
        '^' => x.checked_pow(u32::try_from(y).ok()?),
        _ => None,
    }
}
impl Desktop<'_> {
    pub(super) fn open_tool(&mut self, n: usize) {
        self.space.view = View::Desk;
        self.wm
            .launch(super::window_manager::App::Tool(n), self.bounds);
        self.space.tools.status[n].clear();
        crate::serial::send("TOOL OPEN\n");
    }
    pub(super) fn tool_click(&mut self, n: usize, x: i32, y: i32, sys: &mut crate::system::System) {
        let Some(a) = self.wm.front().map(|w| w.rect) else {
            return;
        };
        match n {
            0 => {
                if let Some(i) = (0..20).find(|&i| key_box(a, i).contains(x, y)) {
                    self.tool_key(n, Key::Text(KEYS[i] as char));
                }
            }
            1 => self.tool_key(
                n,
                if x < a.x + a.w / 2 {
                    Key::Left
                } else {
                    Key::Right
                },
            ),
            3 => {
                let row = (y - a.y - 76).div_euclid(32);
                if !(0..10).contains(&row) {
                    return;
                }
                let fs = &self.files.fs;
                if let Some(path) = fs
                    .list(ROOT)
                    .filter(|e| !e.directory && e.name.to_ascii_lowercase().ends_with(".wav"))
                    .nth(row as usize)
                    .and_then(|e| fs.path(e.id).ok())
                {
                    self.space.tools.status[n] =
                        crate::audio::play(&mut sys.audio, fs, &path).into();
                }
            }
            8 => self.space.tools.paint.press(a, x, y),
            4 | 7 => self.tool_key(n, Key::Enter),
            5 | 6 if y >= a.y + 100 && y < a.y + 380 => {
                let row = ((y - a.y - 100) / 28) as usize;
                let u = &mut self.space.tools.extra;
                if n == 5 {
                    if !u.draft.is_empty() || row >= u.reminders.len() {
                        return;
                    }
                    u.selected = row;
                } else {
                    u.archive_row = u.archive_row / 10 * 10 + row;
                }
                self.tool_key(n, Key::Enter);
            }
            _ => {}
        }
    }
    pub(super) fn tool_key(&mut self, n: usize, key: Key) {
        let tools = &mut self.space.tools;
        tools.note.shift = self.interaction.shift;
        tools.note.ctrl = self.interaction.ctrl;
        match n {
            0 => {
                let e = &mut tools.expression;
                match key {
                    Key::Backspace | Key::Text('<') => {
                        e.pop();
                    }
                    Key::Text('c' | 'C') => e.clear(),
                    Key::Text('N') => {
                        if e.starts_with('-') {
                            e.remove(0);
                        } else if e.len() < 25 {
                            e.insert(0, '-');
                        }
                    }
                    Key::Enter | Key::Text('=') => {
                        *e = calculate(e).map_or_else(|| "Hata".into(), |v| v.to_string());
                        crate::serial::send(if e == "Hata" {
                            "CALC ERROR\n"
                        } else {
                            "CALC EVALUATED\n"
                        });
                    }
                    Key::Text(ch) if "0123456789+-*/%^".contains(ch) && e.len() < 25 => {
                        if e == "Hata" {
                            e.clear();
                        }
                        e.push(ch);
                    }
                    _ => {}
                }
            }
            1 => match key {
                Key::Left => tools.offset = (tools.offset - 1).max(-1200),
                Key::Right => tools.offset = (tools.offset + 1).min(1200),
                Key::Home => tools.offset = 0,
                _ => {}
            },
            2 => {
                if matches!(key, Key::Save) {
                    let fs = &mut self.files.fs;
                    let result = (1..=crate::vfs::MAX).find_map(|i| {
                        let name = format!("Not-{i}.txt");
                        if fs.list(ROOT).any(|e| e.name == name) {
                            return None;
                        }
                        let id = fs.create(ROOT, &name, false).ok()?;
                        if fs
                            .open(id, true)
                            .and_then(|h| fs.write(h, tools.note.body.as_bytes()))
                            .is_err()
                        {
                            let _ = fs.remove(id);
                            return None;
                        }
                        Some(name)
                    });
                    tools.status[n] = result.unwrap_or_else(|| "Kaydedilemedi".into());
                } else {
                    tools.note.shift = self.interaction.shift;
                    if matches!(key, Key::Copy | Key::Cut | Key::Paste | Key::SelectAll) {
                        tools.note.clipboard(key, &mut self.files.clip);
                    } else {
                        tools.note.edit(key);
                    }
                }
            }
            5 => tools.extra.edit(key),
            6 => match key {
                Key::Up => tools.extra.archive_row = tools.extra.archive_row.saturating_sub(1),
                Key::Down => tools.extra.archive_row = (tools.extra.archive_row + 1).min(47),
                Key::Enter => {
                    tools.status[n] =
                        super::utilities::archive(&mut self.files.fs, tools.extra.archive_row)
                            .unwrap_or_else(|| "Boyut, ad veya biçim hatası".into())
                }
                _ => {}
            },
            8 => match key {
                Key::Enter | Key::Save if self.files.guest => {
                    tools.status[n] = "Misafir kaydedemez".into()
                }
                Key::Enter | Key::Save => {
                    tools.status[n] = tools
                        .paint
                        .save(&mut self.files.fs)
                        .unwrap_or_else(|| "Kayıt başarısız".into())
                }
                Key::Backspace => tools.paint.clear(),
                Key::Text('z' | 'Z') => tools.paint.undo(),
                _ => {}
            },
            7 if matches!(key, Key::Enter) => tools.extra.capture = true,
            4 if matches!(key, Key::Enter) => {
                self.space.dynamic = !self.space.dynamic;
                self.prefs.dawn = false;
                self.recache = true;
            }
            _ => {}
        }
    }
    pub(super) fn draw_tool(&self, c: &mut Canvas<'_>, n: usize, a: Rect) {
        let t = self.palette();
        let mid = a.x + a.w / 2;
        let tools = &self.space.tools;
        match n {
            0 => {
                center(c, mid, a.y + 74, &tools.expression, t.ink, Face::Title);
                for (i, &key) in KEYS.iter().enumerate() {
                    let b = key_box(a, i);
                    let color = if i % 4 == 3 { 0xd57922 } else { 0x515760 };
                    c.round(b, 24, color, 255);
                    center(
                        c,
                        b.x + 24,
                        b.y + 14,
                        &if key == b'N' {
                            String::from("+/-")
                        } else {
                            (key as char).to_string()
                        },
                        0xffffff,
                        Face::Bold,
                    );
                }
            }
            1 => calendar(c, a, tools.offset, t.ink, t.accent),
            5 | 6 => {
                let u = &tools.extra;
                center(
                    c,
                    mid,
                    a.y + 42,
                    if n == 5 {
                        "Yaz ve Enter ile ekle - Enter tamamla - Del sil"
                    } else {
                        "Kök dizin - Enter ile sıkıştır veya .bzr aç"
                    },
                    t.ink,
                    Face::Body,
                );
                if n == 5 {
                    center(c, mid, a.y + 70, &u.draft, t.accent, Face::Body);
                }
                let draw = |c: &mut Canvas<'_>, i: usize, name: &str| {
                    let y = a.y + 100 + 28 * (i % 10) as i32;
                    let selected = if n == 5 { u.selected } else { u.archive_row };
                    if i == selected {
                        c.round(Rect::new(a.x + 14, y, a.w - 28, 27), 7, t.accent, 118);
                    }
                    center(c, mid, y + 4, name, t.ink, Face::Body);
                };
                if n == 5 {
                    for (i, (text, done)) in u.reminders.iter().enumerate() {
                        draw(c, i, &format!("[{}] {text}", if *done { "x" } else { " " }));
                    }
                } else {
                    for (i, e) in self
                        .files
                        .fs
                        .list(ROOT)
                        .filter(|e| !e.directory)
                        .enumerate()
                        .skip(u.archive_row / 10 * 10)
                        .take(10)
                    {
                        draw(c, i, &e.name);
                    }
                }
            }
            8 => tools.paint.draw(c, a, t.ink),
            7 => center(
                c,
                mid,
                a.y + 155,
                "Enter ile PPM ekran alıntısı kaydet",
                t.ink,
                Face::Body,
            ),
            2 => {
                let body = Rect::new(a.x + 18, a.y + 52, a.w - 36, a.h - 118);
                c.clipped(body, |c| tools.note.draw(c, body, t));
                center(
                    c,
                    mid,
                    a.bottom() - 62,
                    "Ctrl+S   Yeni bir metin dosyası olarak kaydet",
                    t.ink,
                    Face::Small,
                );
            }
            3 => {
                center(
                    c,
                    mid,
                    a.y + 46,
                    "Kök klasördeki kısa PCM WAV dosyaları",
                    t.ink,
                    Face::Body,
                );
                let mut empty = true;
                for (count, e) in self
                    .files
                    .fs
                    .list(ROOT)
                    .filter(|e| !e.directory && e.name.to_ascii_lowercase().ends_with(".wav"))
                    .take(10)
                    .enumerate()
                {
                    center(
                        c,
                        mid,
                        a.y + 80 + 32 * count as i32,
                        &e.name,
                        t.ink,
                        Face::Bold,
                    );
                    empty = false;
                }
                if empty {
                    center(
                        c,
                        mid,
                        a.y + 142,
                        "WAV dosyası bulunamadı",
                        t.ink,
                        Face::Body,
                    );
                }
            }
            _ => {
                center(
                    c,
                    mid,
                    a.y + 120,
                    "Yerel saate göre duvar kâğıdı   07.00 / 19.00",
                    t.ink,
                    Face::Body,
                );
                center(
                    c,
                    mid,
                    a.y + 170,
                    if self.space.dynamic {
                        "Açık - Kapatmak için Enter"
                    } else {
                        "Kapalı - Açmak için Enter"
                    },
                    t.ink,
                    Face::Bold,
                );
            }
        }
        center(
            c,
            mid,
            a.bottom() - 32,
            &tools.status[n],
            t.ink,
            Face::Small,
        );
    }
}
fn calendar(c: &mut Canvas<'_>, a: Rect, offset: i32, ink: u32, accent: u32) {
    let mid = a.x + a.w / 2;
    let Some((year, month, day)) = crate::system::date() else {
        center(c, mid, a.y + 60, "RTC okunamadı", ink, Face::Body);
        return;
    };
    let total = year * 12 + month - 1 + offset;
    let y = total / 12;
    let m = (total % 12) as usize;
    let prior = y - i32::from(m < 2);
    let first =
        (prior + prior / 4 - prior / 100 + prior / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m])
            % 7;
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [
        31,
        28 + i32::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][m];
    center(
        c,
        mid,
        a.y + 55,
        &format!("<     {:02} / {y}     >", m + 1),
        ink,
        Face::Title,
    );
    for (i, label) in ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"]
        .iter()
        .enumerate()
    {
        center(
            c,
            mid + (i as i32 - 3) * 66,
            a.y + 108,
            label,
            ink,
            Face::Small,
        );
    }
    for d in 1..=days {
        let i = first + d - 1;
        let x = mid + (i % 7 - 3) * 66;
        let top = a.y + 150 + i / 7 * 42;
        if offset == 0 && d == day {
            c.round(Rect::new(x - 17, top - 7, 34, 34), 17, accent, 230);
        }
        center(c, x, top, &d.to_string(), ink, Face::Body);
    }
}
