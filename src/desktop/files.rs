use super::{text::Document, window_manager::App};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    keyboard::Key,
    ui::{
        icon::document as icon,
        label::{center, label},
    },
    vfs::{Error, Id, RamFs, Vfs, ROOT},
};
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;

#[derive(Clone, Copy)]
enum Prompt {
    Find,
    Address,
    Empty,
    Create(bool),
    Rename(Id),
    Delete(Id),
    SaveAs,
    Discard(bool),
}
type TabState = (Id, usize, usize, String, Vec<Id>, Vec<Id>);
pub struct Files {
    pub(super) photo: Option<Id>,
    pub(super) video: Option<super::video::Video>,
    pub(super) guest: bool,
    pub(super) web: super::browser::Browser,
    pub(super) fs: RamFs,
    pub(super) dir: Id,
    pub(super) picked: Vec<Id>,
    pub(super) positions: Vec<(Id, i32, i32)>,
    pub(super) clip: String,
    pub(super) transfer: Vec<Id>,
    pub(super) cut: bool,
    pub(super) grid: bool,
    pub(super) spacing: i32,
    pub(super) side: i32,
    alternate: Option<TabState>,
    tab_two: bool,
    view: usize,
    scroll: Option<(i32, i32, u64)>,
    sort: usize,
    filter: String,
    back: Vec<Id>,
    forward: Vec<Id>,
    selected: usize,
    last: Option<(Id, u64)>,
    pub(super) doc: Document,
    prompt: Option<(App, Prompt)>,
    name: String,
    status: &'static str,
    pub tr: bool,
    pub close_requested: bool,
}
impl Default for Files {
    fn default() -> Self {
        Self {
            photo: None,
            video: None,
            guest: false,
            web: Default::default(),
            fs: crate::biz::volume(),
            dir: ROOT,
            picked: Vec::new(),
            positions: Vec::new(),
            clip: String::new(),
            transfer: Vec::new(),
            cut: false,
            grid: true,
            spacing: 0,
            side: 64,
            alternate: None,
            tab_two: false,
            view: 0,
            scroll: None,
            sort: 0,
            filter: String::new(),
            back: Vec::new(),
            forward: Vec::new(),
            selected: 0,
            last: None,
            doc: Document::default(),
            prompt: None,
            name: String::new(),
            status: "",
            tr: false,
            close_requested: false,
        }
    }
}
pub(super) fn buttons(app: App) -> &'static [&'static str] {
    if app == App::Text {
        &["Yeni", "Aç", "Kaydet"]
    } else {
        &[
            "Geri",
            "İleri",
            "Üst",
            "Klasör +",
            "Dosya +",
            "Ad değiştir",
            "Sil",
            "Aç",
        ]
    }
}
fn button(r: Rect, i: usize, app: App) -> Rect {
    if app == App::Files {
        let step = (r.w - 156) / 8;
        return Rect::new(r.x + 144 + i as i32 * step, r.y + 40, step - 2, 28);
    }
    Rect::new(r.x + 12 + i as i32 * 91, r.y + 40, 86, 28)
}
fn side_button(r: Rect, i: i32) -> Rect {
    Rect::new(r.x + 10, r.y + 103 + i * 31, 122, 28)
}
pub(super) fn file_icon(e: &crate::vfs::Entry) -> App {
    if e.directory {
        App::Folders
    } else if e.name.ends_with(".biz") {
        App::Launcher
    } else if e.name.ends_with(".ppm") || super::image::encoded(&e.name) {
        App::Photos
    } else {
        App::Text
    }
}
fn err(e: Error) -> &'static str {
    match e {
        Error::Exists => "Bu ad kullanılıyor.",
        Error::Denied => "Yazma izni yok.",
        Error::NotEmpty => "Klasör boş değil.",
        Error::Full => "Kapasite dolu.",
        Error::Missing => "Öğe bulunamadı.",
        _ => "Geçersiz ad veya dosya türü.",
    }
}
impl Files {
    pub(super) fn selected_id(&self) -> Option<Id> {
        self.items().get(self.selected).copied()
    }
    pub(super) fn goto(&mut self, id: Id) {
        self.filter.clear();
        self.picked.clear();
        if id != self.dir {
            if self.back.len() == 64 {
                self.back.remove(0);
            }
            self.back.push(self.dir);
            self.forward.clear();
            self.dir = id;
        }
        self.scroll = None;
        self.selected = 0;
        self.last = None;
    }
    fn ask(&mut self, app: App, p: Prompt) {
        self.name.clear();
        self.status = "";
        self.prompt = Some((app, p));
    }
    pub fn close(&mut self, app: App) -> bool {
        if app == App::Text && self.doc.dirty {
            self.ask(app, Prompt::Discard(true));
            return false;
        }
        if app == App::Text {
            self.doc = Document::default();
        }
        if self.prompt.is_some_and(|(a, _)| a == app) {
            self.prompt = None
        }
        true
    }
    pub(super) fn open(&mut self, id: Id) -> Option<App> {
        if self.fs.inside(id, crate::vfs::BIN) {
            self.restore(Some(id));
            return None;
        }
        let e = self.fs.stat(id).ok()?;
        if e.directory {
            self.goto(id);
            return Some(App::Files);
        }
        if e.name.ends_with(".y4m") {
            let Some(video) = self
                .fs
                .open(id, false)
                .and_then(|h| self.fs.read(h))
                .ok()
                .and_then(super::video::Video::open)
            else {
                self.status = "Geçersiz Y4M videosu";
                return None;
            };
            self.video = Some(video);
            return Some(App::Photos);
        }
        if e.name.ends_with(".html") || e.name.ends_with(".htm") {
            let path = self.fs.path(id).ok()?;
            self.web.visit(&self.fs, &path);
            return Some(App::Web);
        }
        if e.name.ends_with(".ppm") || super::image::encoded(&e.name) {
            if super::image::encoded(&e.name) || super::preferences::ppm(&self.fs, id).is_some() {
                self.photo = Some(id);
                self.video = None;
                return Some(App::Photos);
            }
            self.locate(id);
            return Some(App::Files);
        }
        if e.name.ends_with(".biz") {
            if self.guest {
                self.status = "Misafir uygulama çalıştıramaz.";
                return None;
            }
            self.status = match crate::biz::open(&self.fs, id) {
                Ok(_) => "Uygulama başlatıldı.",
                Err(reason) => reason,
            };
            return None;
        }
        if self.doc.dirty {
            self.prompt = None;
            self.status = "Önce açık belgeyi kaydedin.";
            return Some(App::Text);
        }
        let data = self.fs.open(id, false).and_then(|h| self.fs.read(h));
        match data.ok().and_then(|b| core::str::from_utf8(b).ok()) {
            Some(s) => {
                self.doc.load(id, s);
                let _ = writeln!(crate::serial::Log, "TEXT OPEN {} bytes", s.len());
                self.prompt = None;
                self.status = "";
                Some(App::Text)
            }
            None => {
                self.status = "UTF-8 metin açılamadı.";
                None
            }
        }
    }
    fn save(&mut self, id: Id) -> Result<(), Error> {
        let h = self.fs.open(id, true)?;
        self.fs.write(h, self.doc.body.as_bytes())?;
        let _ = writeln!(
            crate::serial::Log,
            "TEXT SAVE {} bytes",
            self.doc.body.len()
        );
        self.doc.id = Some(id);
        self.doc.dirty = false;
        self.status = "Kaydedildi.";
        Ok(())
    }
    fn confirm(&mut self, p: Prompt) -> Result<(), Error> {
        match p {
            Prompt::Find => {
                self.filter.clone_from(&self.name);
                self.scroll = None;
                self.selected = 0;
                self.picked.clear();
            }
            Prompt::Empty => {
                self.fs.empty_bin();
                self.positions.retain(|v| self.fs.stat(v.0).is_ok());
                self.picked.clear();
                self.scroll = None;
                self.selected = 0;
            }
            Prompt::Address => {
                let mut dir = ROOT;
                for part in self.name.split('/').filter(|s| !s.is_empty()) {
                    dir = self
                        .fs
                        .list(dir)
                        .find(|e| e.directory && e.name == part)
                        .ok_or(Error::Missing)?
                        .id;
                }
                self.goto(dir);
            }
            Prompt::Create(folder) => {
                let id = self.fs.create(self.dir, &self.name, folder)?;
                self.filter.clear();
                self.picked.clear();
                self.selected = self.items().iter().position(|&v| v == id).unwrap_or(0);
            }
            Prompt::Rename(id) => self.fs.rename(id, &self.name)?,
            Prompt::Delete(id) => {
                if self.doc.id == Some(id) && self.doc.dirty {
                    return Err(Error::Denied);
                }
                let ids = self.targets(id);
                if self
                    .doc
                    .id
                    .is_some_and(|item| ids.iter().any(|&v| self.fs.inside(item, v)))
                {
                    if self.doc.dirty {
                        return Err(Error::Denied);
                    }
                    self.doc = Document::default();
                }
                self.fs.discard(&ids)?;
                self.picked.clear();
                self.back.retain(|&v| !self.fs.inside(v, crate::vfs::BIN));
                self.forward
                    .retain(|&v| !self.fs.inside(v, crate::vfs::BIN));
                if self.doc.id == Some(id) {
                    self.doc = Document::default()
                }
                self.back.retain(|v| *v != id);
                self.forward.retain(|v| *v != id);
                self.selected = self.selected.min(self.items().len().saturating_sub(1));
            }
            Prompt::SaveAs => {
                let id = self.fs.create(self.dir, &self.name, false)?;
                if let Err(e) = self.save(id) {
                    let _ = self.fs.remove(id);
                    return Err(e);
                }
            }
            Prompt::Discard(close) => {
                self.doc = Document::default();
                self.close_requested = close;
            }
        }
        self.prompt = None;
        Ok(())
    }
    pub(super) fn action(&mut self, app: App, i: usize) -> Option<App> {
        self.status = "";
        self.prompt = None;
        self.last = None;
        let id = self.selected_id();
        if app == App::Text {
            match i {
                0 if self.doc.dirty => self.ask(app, Prompt::Discard(false)),
                0 => self.doc = Document::default(),
                1 => return Some(App::Files),
                2 => {
                    if let Some(id) = self.doc.id {
                        if let Err(e) = self.save(id) {
                            self.status = err(e)
                        }
                    } else {
                        self.ask(app, Prompt::SaveAs)
                    }
                }
                _ => {}
            }
        } else {
            if i <= 2 {
                self.filter.clear();
                self.picked.clear();
            }
            match i {
                0 => {
                    if let Some(prev) = self.back.pop() {
                        self.forward.push(self.dir);
                        self.dir = prev;
                        self.selected = 0
                    }
                }
                1 => {
                    if let Some(next) = self.forward.pop() {
                        self.back.push(self.dir);
                        self.dir = next;
                        self.selected = 0
                    }
                }
                2 => {
                    if let Ok(e) = self.fs.stat(self.dir) {
                        self.goto(e.parent)
                    }
                }
                3..=6 if self.dir == crate::vfs::BIN => self.status = "Geri yüklemek için Enter",
                3 | 4 => self.ask(app, Prompt::Create(i == 3)),
                5 => self.ask(app, Prompt::Rename(id?)),
                6 => self.ask(app, Prompt::Delete(id?)),
                7 => return self.open(id?),
                _ => {}
            }
        }
        None
    }
    fn switch_tab(&mut self) {
        let saved = self
            .alternate
            .get_or_insert_with(|| (ROOT, 0, 0, String::new(), Vec::new(), Vec::new()));
        core::mem::swap(&mut self.dir, &mut saved.0);
        core::mem::swap(&mut self.selected, &mut saved.1);
        core::mem::swap(&mut self.view, &mut saved.2);
        core::mem::swap(&mut self.filter, &mut saved.3);
        core::mem::swap(&mut self.back, &mut saved.4);
        core::mem::swap(&mut self.forward, &mut saved.5);
        if self.dir != crate::vfs::BIN && !self.fs.stat(self.dir).is_ok_and(|e| e.directory) {
            self.dir = ROOT;
        }
        self.picked.clear();
        self.scroll = None;
        self.last = None;
        self.tab_two = !self.tab_two;
        crate::serial::send("FILES TAB SWITCH\n");
    }
    pub fn key(&mut self, app: App, key: Key) -> Option<App> {
        self.status = "";
        if app == App::Text && matches!(key, Key::Save) {
            return self.action(app, 2);
        }
        if let Some((owner, p)) = self.prompt {
            if owner == app {
                match key {
                    Key::Escape => self.prompt = None,
                    Key::Enter => {
                        if let Err(e) = self.confirm(p) {
                            self.status = err(e)
                        }
                    }
                    Key::Backspace => {
                        self.name.pop();
                    }
                    Key::Text(ch)
                        if !matches!(p, Prompt::Delete(_) | Prompt::Discard(_))
                            && self.name.len() + ch.len_utf8() <= 40 =>
                    {
                        self.name.push(ch)
                    }
                    _ => {}
                }
                return None;
            }
        }
        if app == App::Text {
            match key {
                Key::Copy | Key::Cut | Key::Paste | Key::SelectAll | Key::Undo => {
                    self.transfer.clear();
                    self.doc.clipboard(key, &mut self.clip);
                }
                Key::New => return self.action(app, 0),
                Key::Open => return self.action(app, 1),

                _ => {
                    if !self.doc.edit(key) {
                        self.status = "192 KiB sınırı."
                    }
                }
            }
        } else {
            let end = self.items().len().saturating_sub(1);
            if matches!(key, Key::Up | Key::Down) {
                self.scroll = None;
                self.picked.clear();
            }
            match key {
                Key::Tab => self.switch_tab(),
                Key::Find => self.ask(app, Prompt::Find),
                Key::Address => self.ask(app, Prompt::Address),
                Key::SelectAll => self.picked = self.items(),
                Key::Copy | Key::Cut => {
                    if let Some(id) = self.selected_id() {
                        self.copy_files(id, matches!(key, Key::Cut))
                    }
                }
                Key::Paste => self.paste_files(self.dir),
                Key::Undo => self.restore(None),
                Key::Up => self.selected = self.selected.saturating_sub(1),
                Key::Down => self.selected = (self.selected + 1).min(end),
                Key::Left => return self.action(app, 0),
                Key::Right => return self.action(app, 1),
                Key::Backspace => return self.action(app, 2),
                Key::New => return self.action(app, 4),
                Key::Protect => {
                    let id = self.selected_id()?;
                    let readonly = self.fs.stat(id).ok()?.writable;
                    self.status = match self.fs.protect(id, readonly) {
                        Ok(()) if readonly => "Salt okunur.",
                        Ok(()) => "Yazılabilir.",
                        Err(e) => err(e),
                    };
                }
                Key::Rename => return self.action(app, 5),
                Key::Delete => return self.action(app, 6),
                Key::Enter => return self.action(app, 7),
                _ => {}
            }
        }
        None
    }
    pub(super) fn double(&mut self, id: Id) -> Option<App> {
        let now = crate::timer::ticks();
        self.status = "";
        if self
            .last
            .is_some_and(|(prev, t)| prev == id && now.saturating_sub(t) <= 55)
        {
            self.last = None;
            self.open(id)
        } else {
            self.last = Some((id, now));
            None
        }
    }
    pub fn click(&mut self, app: App, r: Rect, x: i32, y: i32) -> Option<App> {
        self.scroll = None;
        for i in 0..buttons(app).len() {
            if button(r, i, app).contains(x, y) {
                return self.action(app, i);
            }
        }
        if app == App::Files {
            if y >= r.y + 72 && y < r.y + 100 {
                if x >= r.right() - 150 {
                    if self.tab_two != (x >= r.right() - 81) {
                        self.switch_tab();
                    }
                } else {
                    self.ask(app, Prompt::Address);
                }
                return None;
            }
            for i in 0..8 {
                if (i == 5 || i == 6) && self.dir != crate::vfs::BIN {
                    continue;
                }
                if side_button(r, i).contains(x, y) {
                    match i {
                        0 => self.goto(ROOT),
                        1 => self.goto(crate::vfs::BIN),
                        2 => self.ask(app, Prompt::Find),
                        3 => self.view = (self.view + 1) % 4,
                        4 => self.sort = (self.sort + 1) % 4,
                        5 => self.restore(self.selected_id()),
                        6 => self.ask(app, Prompt::Empty),
                        _ => self.filter.clear(),
                    }
                    self.scroll = None;
                    self.selected = 0;
                    self.picked.clear();
                    return None;
                }
            }
        }
        None
    }
    pub fn icons(&self, c: &mut Canvas<'_>) {
        for (i, e) in self.fs.list(ROOT).enumerate() {
            let r = self.place(c.bounds, i, e.id);
            self.desktop_item(c, r, &e.name, self.picked.contains(&e.id), |c, tile| {
                icon(c, file_icon(e), tile)
            });
        }
    }
    pub(super) fn desktop_item(
        &self,
        c: &mut Canvas<'_>,
        r: Rect,
        name: &str,
        selected: bool,
        paint: impl FnOnce(&mut Canvas<'_>, Rect),
    ) {
        if c.visible(r).w == 0 || c.visible(r).h == 0 {
            return;
        }
        let mid = r.x + r.w / 2;
        let tile = Rect::new(mid - self.side / 2, r.y + 3, self.side, self.side);
        if selected {
            c.round(tile.pad(3), 10, 0x152031, 85);
        }
        paint(c, tile);
        super::captions::draw(c, r, tile.bottom() + super::golden::GRID.2, name, selected);
    }
    pub fn draw(&self, c: &mut Canvas<'_>, app: App, r: Rect, t: super::theme::Theme) {
        let (title, bar, ruler, base) = super::golden::EDIT;
        c.round(
            Rect::new(r.x + 1, r.y + title, r.w - 2, bar),
            0,
            0xffffff,
            7,
        );
        if app == App::Text {
            for x in (0..r.w - 36).step_by(10) {
                let height = if x % 50 == 0 { 6 } else { 3 };
                c.round(
                    Rect::new(r.x + 18 + x, r.y + ruler + 5 - height, 1, height),
                    0,
                    0xffffff,
                    88,
                );
            }
        }
        c.round(
            Rect::new(r.x + 1, r.bottom() - 35, r.w - 2, 1),
            0,
            0xffffff,
            27,
        );
        for (i, title) in buttons(app).iter().enumerate() {
            let b = button(r, i, app);
            c.round(b, 13, 0xffffff, 19);
            center(c, b.x + b.w / 2, b.y + 6, title, 0xffffff, Face::Small);
        }
        let x = if app == App::Files {
            c.round(
                Rect::new(r.x + 1, r.y + 32, 134, r.h - 68),
                0,
                0x2b292a,
                255,
            );
            label(c, r.x + 18, r.y + 46, "Favoriler", 0xbab7b9);
            label(c, r.x + 18, r.y + 76, "Konumlar", 0x959499);
            for i in 0..2 {
                let b = Rect::new(r.right() - 150 + i * 69, r.y + 74, 66, 24);
                c.round(
                    b,
                    10,
                    0xffffff,
                    if self.tab_two == (i == 1) { 42 } else { 12 },
                );
                center(
                    c,
                    b.x + 33,
                    b.y + 4,
                    if i == 0 { "Sekme 1" } else { "Sekme 2" },
                    0xffffff,
                    Face::Small,
                );
            }
            r.x + 146
        } else {
            r.x + 18
        };
        let id = if app == App::Text {
            self.doc.id.unwrap_or(self.dir)
        } else {
            self.dir
        };
        let path = if id == crate::vfs::BIN {
            "Çöp Kutusu".into()
        } else {
            self.fs.path(id).unwrap_or_default()
        };
        let path = if app == App::Files && !self.filter.is_empty() {
            format!("{path}    Ara: {}", self.filter)
        } else {
            path
        };
        let tail = path
            .char_indices()
            .rev()
            .nth(if app == App::Files { 29 } else { 49 })
            .map_or(0, |(i, _)| i);
        let marker = if app == App::Text && self.doc.dirty {
            " *"
        } else {
            ""
        };
        label(
            c,
            x,
            r.y + 78,
            &format!("RAM  {}{}", &path[tail..], marker),
            0xa8cef9,
        );
        if app == App::Text {
            let body = Rect::new(x, r.y + base + 8, r.w - 36, r.h - base - 48);
            let sheet = body.pad(7);
            c.round(sheet, 7, t.glass, 255);
            c.clipped(body, |c| self.doc.draw(c, body, t));
        } else {
            self.browser(c, r);
        }
        let y = r.bottom() - 29;
        let layout = if self.tr { "TR" } else { "US" };
        let mut msg = String::new();
        if let Some((owner, p)) = self.prompt {
            if owner == app {
                let mode = match p {
                    Prompt::Find => "Ara",
                    Prompt::Address => "Klasör yolu",
                    Prompt::Empty => "Çöp kutusu boşaltılsın mı?",
                    Prompt::Create(true) => "Klasör adı",
                    Prompt::Create(false) => "Dosya adı",
                    Prompt::SaveAs => "Farklı kaydet",
                    Prompt::Rename(_) => "Yeni ad",
                    Prompt::Delete(_) => "Silinsin mi?",
                    Prompt::Discard(_) => "Kaydedilmemiş değişiklikler silinsin mi?",
                };
                let _ = write!(msg, "{mode}  {}  [Enter / Esc]", self.name);
            }
        }
        if msg.is_empty() {
            if app == App::Text {
                let _ = write!(
                    msg,
                    "F10 {layout}   Ctrl+N Yeni   Ctrl+O Aç   Ctrl+S Kaydet   {} / 196608 B",
                    self.doc.body.len()
                );
            } else {
                let _ = write!(
                    msg,
                    "F10 {layout}   Ctrl+F Ara   Ctrl+L Yol   F2 Ad değiştir   Del Sil   {} öğe",
                    self.fs.list(self.dir).count()
                );
            }
        }
        if !self.status.is_empty() {
            msg = self.status.into()
        }
        label(c, x, y, &msg, 0xf4d694);
    }
}

impl Files {
    pub(super) fn feedback(&self) -> &str {
        self.status
    }
    pub(super) fn reset_selection(&mut self) {
        self.scroll = None;
        self.selected = 0;
    }
    fn items(&self) -> Vec<Id> {
        let query = self.filter.to_lowercase();
        let mut items: Vec<_> = self
            .fs
            .list(self.dir)
            .filter(|e| self.filter.is_empty() || e.name.to_lowercase().contains(&query))
            .collect();
        match self.sort {
            1 => items.sort_by_key(|e| e.name.as_str()),
            2 => items.sort_by_key(|e| match file_icon(e) {
                App::Folders => 0,
                App::Launcher => 1,
                App::Photos => 2,
                _ => 3,
            }),
            3 => items.sort_by_key(|e| self.fs.size(e.id)),
            _ => {}
        }
        items.into_iter().map(|e| e.id).collect()
    }
    pub(super) fn targets(&self, id: Id) -> Vec<Id> {
        if self.picked.contains(&id) {
            self.picked.clone()
        } else {
            alloc::vec![id]
        }
    }
    pub(super) fn copy_files(&mut self, id: Id, cut: bool) {
        self.clip.clear();
        self.cut = cut;
        self.transfer = self.targets(id);
        self.status = if cut {
            "Taşımak için yapıştırın."
        } else {
            "Kopyalandı."
        };
    }
    pub(super) fn paste_files(&mut self, dest: Id) {
        match self.fs.transfer(&self.transfer, dest, !self.cut) {
            Ok(ids) => {
                self.picked = ids;
                if self.cut {
                    self.transfer.clear();
                }
                self.status = "Yapıştırıldı.";
                crate::serial::send("CLIP PASTE\n");
            }
            Err(e) => self.status = err(e),
        }
    }
    pub(super) fn restore(&mut self, id: Option<Id>) {
        self.status = match self.fs.restore(id) {
            Ok(_) => "Geri yüklendi.",
            Err(e) => err(e),
        };
        self.picked.clear();
        self.scroll = None;
        self.selected = 0;
    }
    // Local mesa layout, including room for two caption lines.
    pub(super) fn grid_size(&self) -> (i32, i32) {
        (
            self.side + 42 + self.spacing,
            self.side + 12 + 38 + self.spacing,
        )
    }
    pub(super) fn cell_at(&self, b: Rect, i: usize, saved: Option<(i32, i32)>) -> Rect {
        let (w, h) = self.grid_size();
        let rows = ((b.h - 118) / h).max(1);
        let j = i as i32;
        let (x, y) = saved.unwrap_or((
            b.w + super::golden::GRID.0 - w - j / rows * w,
            30 + super::golden::GRID.1 + j % rows * h,
        ));
        Rect::new(x.clamp(0, b.w - w), y.clamp(30, b.h - 76 - h), w, h)
    }
    pub(super) fn place(&self, b: Rect, i: usize, id: Id) -> Rect {
        self.cell_at(
            b,
            i + 2,
            self.positions
                .iter()
                .find(|v| v.0 == id)
                .map(|v| (v.1, v.2)),
        )
    }
    pub(super) fn choose(&mut self, id: Id, desktop: bool, ctrl: bool, shift: bool) {
        let items: Vec<_> = if desktop {
            self.fs.list(ROOT).map(|e| e.id).collect()
        } else {
            self.items()
        };
        self.picked.retain(|v| items.contains(v));
        let i = items.iter().position(|&v| v == id).unwrap_or(0);
        if shift {
            let a = self
                .picked
                .first()
                .and_then(|v| items.iter().position(|k| k == v))
                .unwrap_or(self.selected.min(items.len().saturating_sub(1)));
            self.picked = items
                .into_iter()
                .skip(a.min(i))
                .take(a.abs_diff(i) + 1)
                .collect();
        } else if ctrl {
            if self.picked.contains(&id) {
                self.picked.retain(|v| *v != id);
            } else {
                self.picked.push(id);
            }
        } else if !self.picked.contains(&id) {
            self.picked.clear();
            self.picked.push(id);
        }
        if !desktop {
            self.selected = i;
        }
    }
    pub(super) fn locate(&mut self, id: Id) {
        if let Ok(e) = self.fs.stat(id) {
            let parent = e.parent;
            let ids = self.targets(id);
            self.goto(parent);
            self.picked = ids;
            self.selected = self.items().iter().position(|&v| v == id).unwrap_or(0);
        }
    }
    pub(super) fn pending(&self) -> bool {
        self.prompt.is_some()
    }
    pub(super) fn open_text(&mut self, id: Id) -> Option<App> {
        if self.doc.dirty {
            return Some(App::Text);
        }
        let bytes = self.fs.read(self.fs.open(id, false).ok()?).ok()?;
        self.doc.load(id, core::str::from_utf8(bytes).ok()?);
        Some(App::Text)
    }
    fn cells(&self, r: Rect) -> (usize, i32, i32) {
        let w = r.w - 305;
        let (cols, h) = match self.view {
            1 => ((w / 90).max(1), 72),
            2 => ((w / 130).max(1), 99),
            3 => (1, 30),
            _ => (1, super::golden::LIST.0),
        };
        ((cols * ((r.h - 138) / h).max(1)) as usize, cols, w / cols)
    }
    pub(super) fn wheel(&mut self, r: Rect, down: bool, still: bool) {
        if self.pending() {
            return;
        }
        let (count, cols, _) = self.cells(r);
        let row = [super::golden::LIST.0, 72, 99, 30][self.view];
        let end = self
            .items()
            .len()
            .saturating_sub(count)
            .div_ceil(cols as usize) as i32
            * row;
        let base = (self.selected / count * count) as i32 / cols * row;
        let (current, target, _) = self.scroll.unwrap_or((base, base, 0));
        let target = (target + if down { row } else { -row }).clamp(0, end);
        self.scroll = Some((
            if still { target } else { current },
            target,
            crate::timer::ticks(),
        ));
    }
    pub(super) fn advance_scroll(&mut self, now: u64) -> bool {
        let Some((value, target, last)) = &mut self.scroll else {
            return false;
        };
        if *value == *target || *last == now {
            return false;
        }
        for _ in 0..now.saturating_sub(*last).min(24) {
            let gap = *target - *value;
            *value += gap.signum() * ((gap.abs() + 2) / 3);
        }
        *last = now;
        true
    }
    fn visible_items(&self, r: Rect) -> (usize, usize, i32) {
        let (count, cols, _) = self.cells(r);
        let h = [super::golden::LIST.0, 72, 99, 30][self.view];
        if let Some((offset, _, _)) = self.scroll {
            (
                (offset / h * cols) as usize,
                count + cols as usize,
                offset % h,
            )
        } else {
            (self.selected / count * count, count, 0)
        }
    }
    fn cell(&self, r: Rect, i: usize) -> Rect {
        let (_, cols, w) = self.cells(r);
        let h = [super::golden::LIST.0, 72, 99, 30][self.view];
        Rect::new(
            r.x + 140 + i as i32 % cols * w,
            r.y + 102 + i as i32 / cols * h - self.visible_items(r).2,
            if self.view == 3 { w / 2 - 2 } else { w - 2 },
            h - 2,
        )
    }
    pub(super) fn hit(&self, r: Rect, x: i32, y: i32) -> Option<Id> {
        if y < r.y + 102 || y >= r.bottom() - 36 {
            return None;
        }
        let (first, count, _) = self.visible_items(r);
        self.items()
            .into_iter()
            .skip(first)
            .take(count)
            .enumerate()
            .find_map(|(i, id)| self.cell(r, i).contains(x, y).then_some(id))
    }
    fn browser(&self, c: &mut Canvas<'_>, r: Rect) {
        let muted = 0xb5c1d6;
        c.round(
            Rect::new(r.x + 5, r.y + 98, 130, r.h - 136),
            10,
            0xffffff,
            12,
        );
        let views = ["Liste", "Küçük simge", "Büyük simge", "Sütunlar"];
        let sort = ["Varsayılan", "İsim", "Tür", "Boyut"];
        for (i, name) in [
            "Masaüstü",
            "Çöp Kutusu",
            "Ara",
            views[self.view],
            sort[self.sort],
            "Geri yükle",
            "Çöpü boşalt",
            "Filtreyi kaldır",
        ]
        .iter()
        .enumerate()
        {
            if (i == 5 || i == 6) && self.dir != crate::vfs::BIN {
                continue;
            }
            let a = side_button(r, i as i32);
            c.round(
                a,
                7,
                0xcad6e6,
                if (i == 0 && self.dir == ROOT) || (i == 1 && self.dir == crate::vfs::BIN) {
                    85
                } else {
                    0
                },
            );
            let mark = Rect::new(a.x + 7, a.y + 8, 12, 11);
            c.outline(mark, 0x53a8ff);
            if i < 2 {
                c.stroke(
                    (mark.x + 1, mark.y - 2),
                    (mark.x + 5, mark.y - 2),
                    1,
                    0x53a8ff,
                );
            }
            crate::graphics::font::draw(c, a.x + 26, a.y + 6, name, 0xf3f5ff, Face::Small);
        }
        let items = self.items();
        let count = self.cells(r).0;
        let (first, limit, _) = self.visible_items(r);
        if items.len() > count {
            let track = r.h - 144;
            let height = (track * count as i32 / items.len() as i32).max(14);
            let offset = (track - height) * first.min(items.len() - count) as i32
                / (items.len() - count) as i32;
            c.round(
                Rect::new(r.right() - 165, r.y + 102 + offset, 4, height),
                2,
                0xffffff,
                110,
            );
        }
        if items.is_empty() {
            label(c, r.x + 150, r.y + 114, "Öğe yok", muted);
        }
        c.clipped(Rect::new(r.x + 140, r.y + 102, r.w - 305, r.h - 138), |c| {
            for (n, &id) in items.iter().skip(first).take(limit).enumerate() {
                let Ok(e) = self.fs.stat(id) else { continue };
                let b = self.cell(r, n);
                if self.picked.contains(&id)
                    || (self.picked.is_empty() && first + n == self.selected)
                {
                    c.round(b, 7, 0x087cf7, 255);
                } else if self.view == 0 && n % 2 == 1 {
                    c.round(b, 5, 0xffffff, 11);
                }
                let size = [super::golden::LIST.1, 33, 54, 20][self.view];
                c.clipped(b, |c| {
                    let x = if matches!(self.view, 0 | 3) {
                        b.x + 4
                    } else {
                        b.x + (b.w - size) / 2
                    };
                    icon(c, file_icon(e), Rect::new(x, b.y + 4, size, size));
                    if self.view == 3 {
                        label(c, x + 30, b.y + 6, &e.name, 0xffffff);
                    } else if self.view == 0 {
                        c.clipped(Rect::new(x + 30, b.y, b.w - 117, b.h), |c| {
                            label(c, x + 30, b.y + 2, &e.name, 0xffffff)
                        });
                        label(
                            c,
                            b.right() - 78,
                            b.y + 2,
                            &if e.directory {
                                "Klasör".into()
                            } else {
                                format!("{} B", self.fs.size(id))
                            },
                            0xffffff,
                        );
                    } else {
                        center(
                            c,
                            b.x + b.w / 2,
                            b.y + size + 10,
                            &e.name,
                            0xffffff,
                            Face::Small,
                        );
                    }
                });
            }
        });
        if self.view == 3 {
            if let Some(id) = items.get(self.selected) {
                let col = Rect::new(
                    r.x + 140 + (r.w - 305) / 2,
                    r.y + 102,
                    (r.w - 305) / 2,
                    r.h - 138,
                );
                c.round(col, 7, 0xffffff, 9);
                c.clipped(col, |c| {
                    for (i, e) in self.fs.list(*id).enumerate() {
                        let y = col.y + i as i32 * 30;
                        if y >= col.bottom() {
                            break;
                        }
                        icon(c, file_icon(e), Rect::new(col.x + 5, y + 4, 20, 20));
                        label(c, col.x + 33, y + 6, &e.name, 0xffffff);
                    }
                });
            }
        }
        let a = Rect::new(r.right() - 157, r.y + 102, 145, r.h - 145);
        c.round(a, 10, 0xffffff, 8);
        if let Some(e) = items
            .get(self.selected)
            .and_then(|&id| self.fs.stat(id).ok())
        {
            c.clipped(a, |c| {
                icon(c, file_icon(e), Rect::new(a.x + 48, a.y + 14, 48, 48));
                label(c, a.x + 9, a.y + 74, &e.name, 0xffffff);
                let meta = if e.directory {
                    format!("{} öğe", self.fs.list(e.id).count())
                } else {
                    format!("{} bayt", self.fs.size(e.id))
                };
                label(c, a.x + 9, a.y + 100, &meta, muted);
                label(
                    c,
                    a.x + 9,
                    a.y + 123,
                    if e.writable {
                        "Yazılabilir"
                    } else {
                        "Salt okunur"
                    },
                    muted,
                );
                if e.name.ends_with(".ppm") {
                    if let Some((w, h, pixels)) = super::preferences::ppm(&self.fs, e.id) {
                        super::theme::cover(
                            c,
                            Rect::new(a.x + 8, a.y + 150, 128, 100),
                            w,
                            h,
                            pixels,
                        );
                    } else {
                        label(c, a.x + 9, a.y + 153, "P6 gerekli", muted);
                    }
                } else if let Some(s) = self
                    .fs
                    .open(e.id, false)
                    .and_then(|h| self.fs.read(h))
                    .ok()
                    .and_then(|s| core::str::from_utf8(s).ok())
                {
                    for (i, line) in s.lines().take(6).enumerate() {
                        label(
                            c,
                            a.x + 9,
                            a.y + 153 + i as i32 * 21,
                            &line.chars().take(17).collect::<String>(),
                            0xffffff,
                        );
                    }
                }
            });
        }
    }
}
