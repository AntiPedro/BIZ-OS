use super::{
    theme::{self, Theme, THEMES},
    Desktop,
};
use crate::{
    graphics::canvas::{Canvas, Rect},
    ui::label::label,
    vfs::{Id, Vfs},
};
use alloc::{format, vec::Vec};
pub(super) struct Prefs {
    pub query: alloc::string::String,
    pub app_positions: [Option<Rect>; 2],
    pub speed: i32,
    pub blur: i32,
    pub opacity: u8,
    pub wall: Option<(usize, usize, Vec<u8>)>,
    light: bool,
    accent: usize,
    pub scale: i32,
    pub lcd: bool,
    pub dawn: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            app_positions: [None; 2],
            query: Default::default(),
            speed: 100,
            blur: 7,
            opacity: 60,
            wall: None,
            light: false,
            accent: 0,
            scale: 100,
            lcd: false,
            dawn: false,
        }
    }
}
const OPTIONS: [&str; 14] = [
    "Tema",
    "Vurgu",
    "Dock boyutu",
    "Dock hizası",
    "Otomatik gizle",
    "Simge boyutu",
    "Simge aralığı",
    "Izgara",
    "Animasyon",
    "Cam opaklığı",
    "Bulanıklık",
    "Fare hızı",
    "Arayüz ölçeği",
    "RGB yazı filtresi",
];
fn relevant(query: &str, i: usize) -> bool {
    query.is_empty() || OPTIONS[i].to_lowercase().contains(&query.to_lowercase())
}
fn choice(r: Rect, i: usize) -> Rect {
    let i = i as i32;
    if i < 6 {
        Rect::new(r.x + 429, r.y + 53 + i * 35, r.w - 450, 30)
    } else {
        Rect::new(
            r.x + super::golden::SETTINGS.2 + (i - 6) % 2 * (343 + super::golden::SETTINGS.3),
            r.y + 268 + (i - 6) / 2 * 40,
            343,
            34,
        )
    }
}
fn on(v: bool) -> &'static str {
    if v {
        "Açık"
    } else {
        "Kapalı"
    }
}
impl Desktop<'_> {
    pub(super) fn palette(&self) -> Theme {
        let mut t = THEMES[self.theme];
        if self.prefs.light {
            t.ink = 0x14202f;
            t.glass = 0xe8edf6;
        }
        t.accent = [t.accent, 0x35b99f, 0xda8c64, 0x9270ec][self.prefs.accent];
        t
    }
    pub(super) fn preference_click(&mut self, r: Rect, x: i32, y: i32) {
        let Some(i) = (0..OPTIONS.len())
            .find(|&i| relevant(&self.prefs.query, i) && choice(r, i).contains(x, y))
        else {
            return;
        };
        let p = &mut self.prefs;
        match i {
            0 => p.light = !p.light,
            1 => p.accent = (p.accent + 1) % 4,
            2 => {
                self.dock.size = match self.dock.size {
                    0 => 4,
                    4 => -8,
                    _ => 0,
                }
            }
            3 => self.dock.position = (self.dock.position + 1) % 3,
            4 => self.dock.auto = !self.dock.auto,
            5 => {
                self.files.side = match self.files.side {
                    40 => 52,
                    52 => 64,
                    _ => 40,
                }
            }
            6 => {
                self.files.spacing = match self.files.spacing {
                    0 => 12,
                    12 => -6,
                    _ => 0,
                }
            }
            7 => self.files.grid = !self.files.grid,
            8 => self.dock.still = !self.dock.still,
            9 => {
                p.opacity = match p.opacity {
                    60 => 130,
                    130 => 235,
                    _ => 60,
                }
            }
            10 => p.blur = (p.blur + 7) % 21,
            11 => {
                p.speed = match p.speed {
                    100 => 150,
                    150 => 75,
                    _ => 100,
                }
            }
            13 => p.lcd = !p.lcd,
            _ => {
                p.scale = match p.scale {
                    100 => 120,
                    120 => 150,
                    150 => 200,
                    _ => 100,
                };
            }
        }
        crate::serial::send("PREFERENCE CHANGED\n");
    }
    pub(super) fn draw_preferences(&self, c: &mut Canvas<'_>, r: Rect, t: Theme) {
        let p = &self.prefs;
        for (i, title) in OPTIONS.iter().enumerate() {
            if !relevant(&p.query, i) {
                continue;
            }
            let b = choice(r, i);
            let value: alloc::string::String = match i {
                0 => {
                    if p.light {
                        "Açık".into()
                    } else {
                        "Koyu".into()
                    }
                }
                1 => ["Mavi", "Nane", "Bakır", "Mor"][p.accent].into(),
                2 => match self.dock.size {
                    4 => "Büyük",
                    -8 => "Küçük",
                    _ => "Orta",
                }
                .into(),
                3 => ["Orta", "Sol", "Sağ"][self.dock.position].into(),
                4 => on(self.dock.auto).into(),
                5 => format!("{} px", self.files.side),
                6 => format!("{} px", self.files.grid_size().1),
                7 => on(self.files.grid).into(),
                8 => on(!self.dock.still).into(),
                9 => format!("{}%", u32::from(p.opacity) * 100 / 255),
                10 => format!("{} px", p.blur),
                11 => format!("{}%", p.speed),
                13 => {
                    if c.hd {
                        "HiDPI".into()
                    } else {
                        on(p.lcd).into()
                    }
                }
                _ => format!("{}%", p.scale),
            };
            c.round(b, super::golden::SETTINGS.0, t.ink, 18);
            label(c, b.x + super::golden::SETTINGS.1, b.y + 7, title, t.ink);
            label(
                c,
                b.right() - 95,
                b.y + 7,
                &value,
                if p.light { 0x1d5195 } else { t.accent },
            );
        }
    }
    // P6 RGB, one dimensions line. The preferences slot has its own size limit.
    pub(super) fn wall_from(&mut self, id: Id) {
        let parsed = ppm(&self.files.fs, id)
            .filter(|(_, _, data)| data.len() <= crate::vfs::LIMIT)
            .map(|(w, h, data)| (w, h, data.to_vec()));
        if let Some(wall) = parsed {
            self.prefs.dawn = false;
            self.prefs.wall = Some(wall);
            self.recache = true;
        } else {
            self.notify("Geçersiz P6 duvar kâğıdı".into());
        }
    }
    pub(super) fn wallpaper(&self, c: &mut Canvas<'_>) {
        if self.prefs.dawn {
            theme::dawn(c);
        } else if let Some((w, h, data)) = &self.prefs.wall {
            let b = c.bounds;
            theme::cover(c, b, *w, *h, data);
            c.cache_background();
            c.soften_background(Rect::new(0, 0, b.w, super::menu_bar::HEIGHT));
        } else {
            theme::wallpaper(c, THEMES[self.theme]);
        }
    }
}

pub(super) fn ppm(fs: &crate::vfs::RamFs, id: Id) -> Option<(usize, usize, &[u8])> {
    let data = fs.read(fs.open(id, false).ok()?).ok()?;
    let mut lines = data.splitn(4, |&b| b == 10);
    if lines.next()? != b"P6" {
        return None;
    }
    let mut dims = core::str::from_utf8(lines.next()?).ok()?.split_whitespace();
    let w = dims.next()?.parse::<usize>().ok()?;
    let h = dims.next()?.parse::<usize>().ok()?;
    if dims.next().is_some() || w == 0 || h == 0 || lines.next()? != b"255" {
        return None;
    }
    let pixels = lines.next()?;
    if w.checked_mul(h)?.checked_mul(3)? != pixels.len() {
        return None;
    }
    Some((w, h, pixels))
}

impl Desktop<'_> {
    pub(super) fn layout(&self) -> crate::storage::Layout {
        crate::storage::Layout {
            prefs: self.export(),
            positions: self.files.positions.clone(),
            apps: self.prefs.app_positions.map(|r| r.map(|a| (a.x, a.y))),
            wall: self.prefs.wall.clone(),
        }
    }
    fn export(&self) -> [u8; 16] {
        let p = &self.prefs;
        [
            1,
            self.theme as u8,
            p.dawn as u8,
            p.light as u8,
            p.accent as u8,
            p.blur as u8,
            p.opacity,
            p.speed as u8,
            p.lcd as u8,
            self.files.grid as u8,
            self.files.side as u8,
            self.dock.auto as u8,
            self.dock.still as u8,
            self.dock.position as u8,
            self.dock.size as i8 as u8,
            p.scale as u8,
        ]
    }
    pub(super) fn import(&mut self, b: [u8; 16]) {
        if b[0] != 1 {
            return;
        }
        self.theme = usize::from(b[1] % 2);
        let p = &mut self.prefs;
        p.dawn = b[2] != 0;
        p.light = b[3] != 0;
        p.accent = usize::from(b[4] % 4);
        p.blur = i32::from(b[5].min(14));
        p.opacity = b[6];
        p.speed = i32::from(b[7].clamp(75, 150));
        p.lcd = b[8] != 0;
        self.files.grid = b[9] != 0;
        self.files.side = i32::from(b[10].clamp(40, 64));
        self.dock.auto = b[11] != 0;
        self.dock.still = b[12] != 0;
        self.dock.position = usize::from(b[13] % 3);
        self.dock.size = i32::from(b[14] as i8).clamp(-8, 4);
        if matches!(b[15], 100 | 120 | 150 | 200) {
            p.scale = i32::from(b[15]);
        }
    }
}
