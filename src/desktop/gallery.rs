use super::{
    golden::PHOTO_HEADER,
    preferences::ppm,
    theme::{self, Theme},
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    ui::label::{center, label},
    vfs::{Id, RamFs},
};
use alloc::format;

#[derive(Clone, Copy)]
enum Photo {
    Builtin,
    Sunset,
    File(Id),
}
#[derive(Default)]
pub(super) struct Gallery {
    selected: Option<Photo>,
    raster: Option<(Id, super::image::Raster)>,
    zoom: i32,
    compact: bool,
    local: bool,
    album: Option<Id>,
    page: usize,
}
impl Gallery {
    pub fn focus(&mut self, fs: &RamFs, id: Id) {
        use crate::vfs::Vfs;
        self.raster = None;
        if fs.stat(id).is_ok_and(|e| super::image::encoded(&e.name)) {
            self.raster = super::image::load(fs, id).map(|r| (id, r));
        }
        self.zoom = 0;
        self.selected = Some(Photo::File(id));
    }
    pub fn back(&mut self) {
        self.zoom = 0;
        self.selected = None;
    }
    fn items<'a>(&self, fs: &'a RamFs) -> impl Iterator<Item = Photo> + 'a {
        let album = self.album;
        [Photo::Builtin, Photo::Sunset]
            .into_iter()
            .take(if self.local { 0 } else { 2 })
            .chain(
                fs.entries()
                    .filter(move |e| {
                        album.is_none_or(|id| e.parent == id)
                            && !e.directory
                            && (e.name.ends_with(".ppm") || super::image::encoded(&e.name))
                    })
                    .map(|e| Photo::File(e.id)),
            )
    }
    fn layout(&self, r: Rect) -> (usize, usize, i32) {
        let (cols, cell) =
            super::golden::PHOTO_GRID[r.w.clamp(0, 4096) as usize][usize::from(self.compact)];
        let size = (cell + 13).max(1);
        let rows = ((r.h - PHOTO_HEADER - 18) / size).max(1);
        (cols as usize, (rows * cols) as usize, size)
    }
    pub fn click(&mut self, r: Rect, x: i32, y: i32, fs: &RamFs) {
        let (cols, count, size) = self.layout(r);
        let pages = self.items(fs).count().div_ceil(count).max(1);
        let page = self.page.min(pages - 1);
        if x < r.x + 161 {
            if (r.y + 6..r.y + 70).contains(&y) {
                self.album = None;
                self.local = y >= r.y + 38;
                crate::serial::send(if self.local {
                    "GALLERY FILES\n"
                } else {
                    "GALLERY LIBRARY\n"
                });
                self.page = 0;
                self.back();
            } else if y >= r.y + 108 && y < r.bottom() - 48 {
                if let Some(folder) = fs
                    .entries()
                    .filter(|e| e.directory)
                    .nth(((y - r.y - 108) / 28) as usize)
                {
                    self.album = Some(folder.id);
                    self.page = 0;
                    self.local = true;
                    self.back();
                }
            }
        } else if self.selected.is_some() {
            if y < r.y + PHOTO_HEADER && x < r.x + 340 {
                self.back();
            } else {
                self.zoom = (self.zoom + 1) % 3;
                crate::serial::send("GALLERY ZOOM\n");
            }
        } else if y < r.y + PHOTO_HEADER {
            match r.right() - x {
                14..=49 => self.page = (page + 1).min(pages - 1),
                50..=85 => self.page = page.saturating_sub(1),
                98..=177 => {
                    self.compact = !self.compact;
                    crate::serial::send("GALLERY GRID\n");
                    self.page = 0;
                }
                _ => {}
            }
        } else {
            let dx = x - r.x - 170;
            let dy = y - r.y - PHOTO_HEADER;
            if dx < 0 || dx / size >= cols as i32 {
                return;
            }
            let i = (dy / size) as usize * cols + (dx / size) as usize;
            if i < count {
                let item = self.items(fs).nth(page * count + i);
                if let Some(Photo::File(id)) = item {
                    self.focus(fs, id);
                } else {
                    self.selected = item;
                }
                if item.is_some() {
                    crate::serial::send("GALLERY PREVIEW\n");
                }
            }
        }
    }
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect, t: Theme, fs: &RamFs) {
        let ink = t.ink;
        let side = Rect::new(r.x, r.y, 161, r.h - 10);
        c.round(side, 0, if t.light() { 0xe5e6e9 } else { 0x292728 }, 255);
        for (i, name) in ["Arşiv", "Dosyalar"].iter().enumerate() {
            let y = r.y + 6 + 32 * i as i32;
            let a = Rect::new(r.x + 8, y, 145, 28);
            if self.album.is_none() && self.local == (i == 1) {
                c.round(a, 8, ink, 30);
            }
            c.outline(Rect::new(r.x + 20, y + 8, 13, 11), t.accent);
            c.stroke((r.x + 21, y + 17), (r.x + 27, y + 11), 1, t.accent);
            label(c, r.x + 43, y + 5, name, ink);
        }
        let (cols, count, size) = self.layout(r);
        label(c, r.x + 18, r.y + 80, "Albümler", ink);
        for (i, folder) in fs.entries().filter(|e| e.directory).enumerate() {
            let row = Rect::new(r.x + 8, r.y + 108 + i as i32 * 28, 145, 27);
            if row.bottom() > r.bottom() - 48 {
                break;
            }
            if self.album == Some(folder.id) {
                c.round(row, 8, t.accent, 95);
            }
            c.clipped(row, |c| label(c, row.x + 12, row.y + 5, &folder.name, ink));
        }
        let total = self.items(fs).count();
        let pages = total.div_ceil(count).max(1);
        let page = self.page.min(pages - 1);
        let x = r.x + 170;
        let y = r.y + PHOTO_HEADER;
        if let Some(id) = self.selected {
            label(c, x + 6, r.y + 10, "<   Arşive dön", ink);
            let a = Rect::new(x, y, r.right() - x - 14, r.bottom() - y - 16);
            let factor = 1 << self.zoom;
            label(
                c,
                r.right() - 128,
                r.y + 10,
                &format!("Yakınlık {factor}x"),
                ink,
            );
            let dest = Rect::new(
                a.x - a.w * (factor - 1) / 2,
                a.y - a.h * (factor - 1) / 2,
                a.w * factor,
                a.h * factor,
            );
            c.clipped(a, |c| {
                if !self.image(c, fs, id, dest) {
                    label(c, x, y, "Görsel açılamadı (PNG/JPEG en çok 320 x 320)", ink);
                }
            });
            return;
        }
        label(c, x + 6, r.y + 10, &format!("Arşiv   {total}"), ink);
        for (dx, w, text) in [
            (177, 79, if self.compact { "Büyüt" } else { "Küçült" }),
            (85, 35, "<"),
            (49, 35, ">"),
        ] {
            c.round(Rect::new(r.right() - dx, r.y + 5, w, 29), 14, ink, 32);
            center(c, r.right() - dx + w / 2, r.y + 11, text, ink, Face::Small);
        }
        if total == 0 {
            label(c, x + 6, y + 18, "Görsel bulunamadı", ink);
        }
        for (i, id) in self.items(fs).skip(page * count).take(count).enumerate() {
            let tile = Rect::new(
                x + (i % cols) as i32 * size,
                y + (i / cols) as i32 * size,
                size,
                size,
            )
            .pad(-6);
            if !self.image(c, fs, id, tile) {
                if let Photo::File(fid) = id {
                    use crate::vfs::Vfs;
                    if let Ok(entry) = fs.stat(fid) {
                        c.round(tile, 10, ink, 18);
                        c.clipped(tile, |c| {
                            center(
                                c,
                                tile.x + tile.w / 2,
                                tile.y + tile.h / 2,
                                &entry.name,
                                ink,
                                Face::Small,
                            )
                        });
                    }
                }
            }
        }
        if pages > 1 {
            center(
                c,
                r.x + 80,
                r.bottom() - 40,
                &format!("{} / {pages}", page + 1),
                ink,
                Face::Small,
            );
        }
    }
    fn image(&self, c: &mut Canvas<'_>, fs: &RamFs, id: Photo, a: Rect) -> bool {
        if let Photo::File(id) = id {
            use crate::vfs::Vfs;
            let Ok(entry) = fs.stat(id) else {
                return false;
            };
            if fs.inside(id, crate::vfs::BIN) {
                return false;
            }
            let image = if super::image::encoded(&entry.name) {
                self.raster
                    .as_ref()
                    .filter(|(saved, _)| *saved == id)
                    .map(|(_, r)| (r.width, r.height, r.rgb.as_slice()))
            } else {
                ppm(fs, id)
            };
            let Some((w, h, data)) = image else {
                return false;
            };
            let width =
                a.w.min((i64::from(a.h) * w as i64 / h as i64) as i32)
                    .max(1);
            let height =
                a.h.min((i64::from(a.w) * h as i64 / w as i64) as i32)
                    .max(1);
            theme::cover(
                c,
                Rect::new(
                    a.x + (a.w - width) / 2,
                    a.y + (a.h - height) / 2,
                    width,
                    height,
                ),
                w,
                h,
                data,
            );
        } else if matches!(id, Photo::Sunset) {
            let w = a.w.min(a.h * 1672 / 941);
            let h = w * 941 / 1672;
            theme::cover(
                c,
                Rect::new(a.x + (a.w - w) / 2, a.y + (a.h - h) / 2, w, h),
                1672,
                941,
                include_bytes!("../../build/strait.rgb"),
            );
        } else {
            super::library::picture(c, a);
        }
        true
    }
}
