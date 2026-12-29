use super::{text::Document, window_manager::App};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    keyboard::Key,
    ui::{
        icon::icon,
        label::{center, label},
    },
    vfs::{Error, Id, RamFs, Vfs, ROOT},
};
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;

#[derive(Clone, Copy)]
enum Prompt {
    Create(bool),
    Rename(Id),
    Delete(Id),
    SaveAs,
    Discard(bool),
}
pub struct Files {
    pub(super) fs: RamFs,
    dir: Id,
    back: Vec<Id>,
    forward: Vec<Id>,
    selected: usize,
    last: Option<(Id, u64)>,
    doc: Document,
    prompt: Option<(App, Prompt)>,
    name: String,
    status: &'static str,
    pub tr: bool,
    pub close_requested: bool,
}
impl Default for Files {
    fn default() -> Self {
        Self {
            fs: crate::biz::volume(),
            dir: ROOT,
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
fn button(r: Rect, i: usize) -> Rect {
    Rect::new(r.x + 12 + i as i32 * 91, r.y + 40, 86, 28)
}
fn rows(r: Rect) -> usize {
    ((r.h - 138) / 30).max(1) as usize
}
fn shortcut(b: Rect, i: usize) -> Rect {
    let n = ((b.h - 142) / 83).max(1);
    let i = i as i32 + 2;
    Rect::new(b.w - 114 - i / n * 110, 42 + i % n * 83, 110, 74)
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
    fn selected_id(&self) -> Option<Id> {
        self.fs.list(self.dir).nth(self.selected).map(|e| e.id)
    }
    fn goto(&mut self, id: Id) {
        if id != self.dir {
            if self.back.len() == 64 {
                self.back.remove(0);
            }
            self.back.push(self.dir);
            self.forward.clear();
            self.dir = id;
        }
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
    fn open(&mut self, id: Id) -> Option<App> {
        let e = self.fs.stat(id).ok()?;
        if e.directory {
            self.goto(id);
            return Some(App::Files);
        }
        if e.name.ends_with(".biz") {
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
            Prompt::Create(folder) => {
                let id = self.fs.create(self.dir, &self.name, folder)?;
                self.selected = self.fs.list(self.dir).position(|e| e.id == id).unwrap_or(0);
            }
            Prompt::Rename(id) => self.fs.rename(id, &self.name)?,
            Prompt::Delete(id) => {
                if self.doc.id == Some(id) && self.doc.dirty {
                    return Err(Error::Denied);
                }
                self.fs.remove(id)?;
                if self.doc.id == Some(id) {
                    self.doc = Document::default()
                }
                self.back.retain(|v| *v != id);
                self.forward.retain(|v| *v != id);
                self.selected = self
                    .selected
                    .min(self.fs.list(self.dir).count().saturating_sub(1));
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
                3 | 4 => self.ask(app, Prompt::Create(i == 3)),
                5 => self.ask(app, Prompt::Rename(id?)),
                6 => self.ask(app, Prompt::Delete(id?)),
                7 => return self.open(id?),
                _ => {}
            }
        }
        None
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
                Key::New => return self.action(app, 0),
                Key::Open => return self.action(app, 1),

                _ => {
                    if !self.doc.edit(key) {
                        self.status = "4 KiB sınırı."
                    }
                }
            }
        } else {
            let end = self.fs.list(self.dir).count().saturating_sub(1);
            match key {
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
    fn double(&mut self, id: Id) -> Option<App> {
        let now = crate::timer::ticks();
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
        for i in 0..buttons(app).len() {
            if button(r, i).contains(x, y) {
                return self.action(app, i);
            }
        }
        if app == App::Files
            && y >= r.y + 102
            && x >= r.x + 10
            && y < r.y + 102 + rows(r) as i32 * 30
        {
            let i = self.selected / rows(r) * rows(r) + ((y - r.y - 102) / 30) as usize;
            let id = self.fs.list(self.dir).nth(i)?.id;
            self.selected = i;
            return self.double(id);
        }
        None
    }
    pub fn desktop_click(&mut self, b: Rect, x: i32, y: i32) -> Option<App> {
        let id = self
            .fs
            .list(ROOT)
            .enumerate()
            .find_map(|(i, e)| shortcut(b, i).contains(x, y).then_some(e.id))?;
        self.double(id)
    }
    pub fn icons(&self, c: &mut Canvas<'_>) {
        for (i, e) in self.fs.list(ROOT).enumerate() {
            let r = shortcut(c.bounds, i);
            if r.x < 0 {
                break;
            }
            let v = c.visible(r);
            if v.w == 0 || v.h == 0 {
                continue;
            }
            icon(
                c,
                if e.directory { App::Folders } else { App::Text },
                Rect::new(r.x + 35, r.y, 40, 40),
            );
            let name: String = e.name.chars().take(10).collect();
            center(c, r.x + 55, r.y + 46, &name, 0x151619, Face::Small);
            center(c, r.x + 55, r.y + 45, &name, 0xffffff, Face::Small);
        }
    }
    pub fn draw(&self, c: &mut Canvas<'_>, app: App, r: Rect) {
        for (i, title) in buttons(app).iter().enumerate() {
            let b = button(r, i);
            c.round(b, 12, 0xffffff, 25);
            center(c, b.x + b.w / 2, b.y + 6, title, 0xffffff, Face::Small);
        }
        let x = r.x + 18;
        let id = if app == App::Text {
            self.doc.id.unwrap_or(self.dir)
        } else {
            self.dir
        };
        let path = self.fs.path(id).unwrap_or_default();
        let tail = path.char_indices().rev().nth(49).map_or(0, |(i, _)| i);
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
            let body = Rect::new(x, r.y + 104, r.w - 36, r.h - 144);
            c.clipped(body, |c| self.doc.draw(c, body));
        } else {
            let count = rows(r);
            let first = self.selected / count * count;
            for (i, e) in self.fs.list(self.dir).enumerate().skip(first).take(count) {
                let y = r.y + 102 + (i - first) as i32 * 30;
                if i == self.selected {
                    c.round(Rect::new(x - 6, y, r.w - 24, 29), 6, 0x087aff, 238)
                }
                icon(
                    c,
                    if e.directory { App::Folders } else { App::Text },
                    Rect::new(x + 3, y + 4, 21, 21),
                );
                label(c, x + 36, y + 6, &e.name, 0xffffff);
                label(
                    c,
                    r.right() - 115,
                    y + 6,
                    if !e.writable {
                        "Salt okunur"
                    } else if e.directory {
                        "Klasör"
                    } else {
                        "Metin"
                    },
                    0xffffff,
                );
            }
            if self.selected_id().is_none() {
                label(c, x, r.y + 115, "Bu klasör boş.", 0xb0b4ba)
            }
        }
        let y = r.bottom() - 29;
        let layout = if self.tr { "TR" } else { "US" };
        let mut msg = String::new();
        if let Some((owner, p)) = self.prompt {
            if owner == app {
                let mode = match p {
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
                    "F10 {layout}   Ctrl+N Yeni   Ctrl+O Aç   Ctrl+S Kaydet   {} / 4096 B",
                    self.doc.body.len()
                );
            } else {
                let _ = write!(
                    msg,
                    "F10 {layout}   Ctrl+N Dosya   F3 Ad değiştir   F4 İzin   Del Sil   {} öğe",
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
