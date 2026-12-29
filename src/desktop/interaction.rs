use super::{theme::Theme, window_manager::App, Desktop};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    keyboard::Key,
    mouse::Pointer,
    serial,
    ui::{
        icon::icon,
        label::{center, label},
    },
    vfs::{Id, Vfs, BIN, ROOT},
};
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;

#[derive(Clone, Copy)]
enum Target {
    Desk,
    File(Id),
    App(App),
    Folder(Id),
}
#[derive(Clone, Copy)]
enum Drag {
    Box(i32, i32),
    Pick(i32, i32, Target, bool),
    Edge(Rect, i32, i32, i32),
}
struct Menu {
    target: Target,
    r: Rect,
    items: Vec<&'static str>,
    hover: Option<usize>,
}
#[derive(Default)]
pub(super) struct Interaction {
    pub ctrl: bool,
    pub shift: bool,
    desktop: bool,
    menu: Option<Menu>,
    drag: Option<Drag>,
    point: (i32, i32),
    pub(super) apps: Vec<App>,
    last: Option<(App, u64)>,
    origin: Vec<Id>,
    notice: Option<(String, u64)>,
    term_all: bool,
    switch_until: u64,
}
const SHORT: [App; 2] = [App::Folders, App::Launcher];
fn area(x: i32, y: i32, p: (i32, i32)) -> Rect {
    Rect::new(
        x.min(p.0),
        y.min(p.1),
        (x - p.0).abs() + 1,
        (y - p.1).abs() + 1,
    )
}
fn overlaps(a: Rect, b: Rect) -> bool {
    let r = a.intersect(b);
    r.w > 0 && r.h > 0
}
impl Desktop<'_> {
    pub(super) fn scene(&self) -> super::animation::Scene {
        let t = self.palette();
        super::animation::Scene {
            front: self.wm.front().map(|w| (w.app, w.rect)),
            windows: self.wm.windows.len(),
            visible: self.wm.windows.iter().filter(|w| !w.hidden).count(),
            popup: self
                .interaction
                .menu
                .as_ref()
                .map(|m| m.r)
                .or_else(|| {
                    self.menu.map(|m| {
                        if m == super::menu_bar::Menu::Controls {
                            Rect::new(self.bounds.w - 400, 26, 400, 460)
                        } else {
                            m.rect()
                        }
                    })
                })
                .or_else(|| self.search.as_ref().map(|_| self.bounds)),
            notice: self.interaction.notice.is_some(),
            selection: self.interaction.apps.len() + self.files.picked.len(),
            theme: (self.theme, t.glass, t.accent),
        }
    }
    pub(super) fn resizing(&self) -> bool {
        matches!(self.interaction.drag, Some(Drag::Edge(..)))
    }
    pub(super) fn notify(&mut self, text: String) {
        self.session.push(&text);
        self.interaction.notice = Some((text, crate::timer::ticks() + 220));
    }
    pub(super) fn expire(&mut self, now: u64) -> bool {
        if self.interaction.switch_until != 0 && now >= self.interaction.switch_until {
            self.interaction.switch_until = 0;
            return true;
        }
        if self.interaction.notice.as_ref().is_some_and(|v| now >= v.1) {
            self.interaction.notice = None;
            true
        } else {
            false
        }
    }
    pub(super) fn selected(&self) -> Option<Id> {
        self.files.picked.first().copied().or_else(|| {
            if self.interaction.desktop {
                None
            } else {
                self.files.selected_id()
            }
        })
    }
    fn file_action(&mut self, id: Option<Id>, index: usize) {
        if let Some(id) = id {
            self.files.locate(id);
        } else if self.interaction.desktop {
            self.files.goto(ROOT);
        }
        self.wm.launch(App::Files, self.bounds);
        if let Some(a) = self.files.action(App::Files, index) {
            self.wm.launch(a, self.bounds);
        }
        self.interaction.desktop = false;
    }
    pub(super) fn open_item(&mut self, id: Id, text: bool) {
        let app = if text {
            self.files.open_text(id)
        } else {
            self.files.open(id)
        };
        if let Some(a) = app {
            self.wm.launch(a, self.bounds);
            self.interaction.desktop = false;
        } else {
            self.notify(self.files.feedback().into());
        }
    }
    fn popup(&mut self, target: Target, x: i32, y: i32, sub: bool) {
        let items: &[&str] = if sub {
            match target {
                Target::File(_) => &["Bız Text"],
                _ => &[
                    "Küçük simgeler",
                    "Orta simgeler",
                    "Büyük simgeler",
                    "Izgaraya hizala",
                ],
            }
        } else {
            match target {
                Target::Desk => &[
                    "Yeni klasör",
                    "Yeni metin belgesi",
                    "Yapıştır",
                    "Simgeleri düzenle",
                    "Görünüm  >",
                    "Yenile",
                    "Duvar kâğıdını değiştir",
                    "Masaüstü ayarları",
                    "Çöp Kutusu",
                ],
                Target::Folder(_) => &[
                    "Aç",
                    "Kes",
                    "Kopyala",
                    "Yapıştır",
                    "Yeniden adlandır",
                    "Sil",
                    "Özellikler",
                ],
                Target::File(id) if self.files.fs.inside(id, BIN) => &["Geri yükle", "Özellikler"],
                Target::File(id)
                    if self
                        .files
                        .fs
                        .stat(id)
                        .is_ok_and(|e| e.name.ends_with(".ppm")) =>
                {
                    &[
                        "Aç",
                        "Duvar kâğıdı yap",
                        "Kes",
                        "Kopyala",
                        "Yeniden adlandır",
                        "Sil",
                        "Özellikler",
                    ]
                }
                Target::File(id)
                    if self
                        .files
                        .fs
                        .stat(id)
                        .is_ok_and(|e| e.name.ends_with(".biz")) =>
                {
                    &["Aç", "Kopyala", "Özellikler"]
                }
                Target::File(_) => &[
                    "Aç",
                    "Birlikte aç  >",
                    "Kes",
                    "Kopyala",
                    "Yeniden adlandır",
                    "Sil",
                    "Özellikler",
                ],
                Target::App(a) => {
                    if self.dock.pinned(a) {
                        &["Aç", "Dock'tan kaldır", "Dock ayarları"]
                    } else {
                        &["Aç", "Dock'a sabitle", "Dock ayarları"]
                    }
                }
            }
        };
        let h = items.len() as i32 * 29 + 14;
        let r = Rect::new(
            x.clamp(4, self.bounds.w - 240),
            y.clamp(28, (self.bounds.h - h - 5).max(28)),
            236,
            h,
        );
        self.interaction.menu = Some(Menu {
            target,
            r,
            items: items.to_vec(),
            hover: None,
        });
        self.menu = None;
        self.search = None;
        serial::send("CONTEXT OPEN\n");
    }
    fn invoke(&mut self, m: Menu, i: usize) {
        let id = match m.target {
            Target::File(id) | Target::Folder(id) => Some(id),
            _ => None,
        };
        let cmd = m.items[i];
        match cmd {
            "Aç" => {
                if let Target::App(a) = m.target {
                    self.interaction.desktop = false;
                    self.wm.launch(a, self.bounds);
                } else if let Some(v) = id {
                    self.open_item(v, false);
                }
            }
            "Yeni klasör" => self.file_action(None, 3),
            "Yeni metin belgesi" => self.file_action(None, 4),
            "Yeniden adlandır" => self.file_action(id, 5),
            "Sil" => self.file_action(id, 6),
            "Kes" | "Kopyala" => {
                if let Some(v) = id {
                    self.files.copy_files(v, cmd == "Kes");
                }
            }
            "Yapıştır" => {
                self.files.paste_files(id.unwrap_or(ROOT));
                self.notify(self.files.feedback().into());
            }
            "Geri yükle" => self.files.restore(id),
            "Çöp Kutusu" => self.bin(),
            "Bız Text" => {
                if let Some(v) = id {
                    self.open_item(v, true);
                }
            }
            "Özellikler" => {
                if let Some(v) = id {
                    if let Ok(e) = self.files.fs.stat(v) {
                        let size = if e.directory {
                            format!("{} öğe", self.files.fs.list(v).count())
                        } else {
                            format!("{} bayt", self.files.fs.size(v))
                        };
                        self.notify(format!(
                            "{}   {}   {}",
                            e.name,
                            size,
                            if e.writable {
                                "Yazılabilir"
                            } else {
                                "Salt okunur"
                            }
                        ));
                    }
                }
            }
            "Görünüm  >" | "Birlikte aç  >" => {
                self.popup(m.target, m.r.right(), m.r.y + i as i32 * 29, true)
            }
            "Dock'tan kaldır" | "Dock'a sabitle" => {
                if let Target::App(a) = m.target {
                    self.dock.toggle(a);
                }
            }
            "Simgeleri düzenle" => {
                self.files.positions.clear();
                self.prefs.app_positions = [None; 2];
            }
            "Küçük simgeler" => self.files.side = 40,
            "Orta simgeler" => self.files.side = 52,
            "Büyük simgeler" => self.files.side = 64,
            "Izgaraya hizala" => self.files.grid = !self.files.grid,
            "Masaüstü ayarları" | "Dock ayarları" => {
                self.interaction.desktop = false;
                self.wm.launch(App::Settings, self.bounds);
            }
            "Duvar kâğıdını değiştir" => {
                self.theme ^= 1;
                self.prefs.dawn = false;
                self.prefs.wall = None;
                self.recache = true;
            }
            "Duvar kâğıdı yap" => {
                if let Some(v) = id {
                    self.wall_from(v);
                }
            }
            "Yenile" => self.recache = true,
            _ => {}
        }
    }
    pub(super) fn bin(&mut self) {
        self.files.goto(BIN);
        self.wm.launch(App::Files, self.bounds);
        self.interaction.desktop = false;
    }
    fn icon_target(&self, x: i32, y: i32) -> Target {
        for (i, e) in self.files.fs.list(ROOT).enumerate() {
            if self.files.place(self.bounds, i, e.id).contains(x, y) {
                return Target::File(e.id);
            }
        }
        for (i, a) in SHORT.iter().enumerate() {
            if self.app_rect(i).contains(x, y) {
                return Target::App(*a);
            }
        }
        Target::Desk
    }
    pub(super) fn app_rect(&self, i: usize) -> Rect {
        self.files.cell_at(
            self.bounds,
            i,
            self.prefs.app_positions[i].map(|r| (r.x, r.y)),
        )
    }
    pub(super) fn shortcut_key(&mut self, key: Key) -> bool {
        if matches!(key, Key::Escape) {
            self.interaction.menu = None;
            self.interaction.drag = None;
            self.wm.drag = None;
            self.interaction.notice = None;
            self.interaction.switch_until = 0;
            return false;
        }
        if self.interaction.menu.is_some() {
            return true;
        }
        if self.search.is_some() {
            return false;
        }
        match key {
            Key::Switch => {
                self.wm.cycle(self.bounds);
                self.interaction.desktop = false;
                self.interaction.switch_until = crate::timer::ticks() + 95;
            }
            Key::Close => self.window_action(2),
            Key::Full => self.wm.full(self.bounds),
            Key::Second => self.wm.duplicate(self.bounds),
            Key::LaunchTerminal | Key::Search => {
                self.interaction.desktop = false;
                self.interaction.menu = None;
                return false;
            }
            _ if self.interaction.desktop || self.wm.active().is_none() => {
                let id = self.selected();
                match key {
                    Key::SelectAll => {
                        self.interaction.apps = SHORT.to_vec();
                        self.files.picked = self.files.fs.list(ROOT).map(|e| e.id).collect();
                        serial::send("DESKTOP ALL\n");
                    }
                    Key::Copy | Key::Cut => {
                        if let Some(v) = id {
                            self.files.copy_files(v, matches!(key, Key::Cut));
                        }
                    }
                    Key::Paste => {
                        self.files.paste_files(ROOT);
                        self.notify(self.files.feedback().into());
                    }
                    Key::Undo => self.files.restore(None),
                    Key::Delete | Key::Rename => {
                        if id.is_some() {
                            self.file_action(id, if matches!(key, Key::Delete) { 6 } else { 5 });
                        }
                    }
                    Key::Enter => {
                        if let Some(v) = id {
                            self.open_item(v, false);
                        } else if let Some(&a) = self.interaction.apps.first() {
                            self.wm.launch(a, self.bounds);
                            self.interaction.desktop = false;
                        }
                    }
                    _ => {}
                }
            }
            _ if self.wm.active() == Some(App::Terminal) => match key {
                Key::SelectAll => {
                    self.interaction.term_all = true;
                    self.notify("Komut satırı seçildi".into());
                }
                Key::Copy | Key::Cut => {
                    self.files.transfer.clear();
                    self.files.clip.clone_from(&self.editor.line);
                    if matches!(key, Key::Cut) {
                        self.editor.line.clear();
                        self.editor.cursor = 0;
                    }
                }
                Key::Paste => {
                    if self.interaction.term_all {
                        self.editor.line.clear();
                        self.editor.cursor = 0;
                    }
                    for ch in self
                        .files
                        .clip
                        .chars()
                        .filter(|v| v.is_ascii_graphic() || *v == ' ')
                    {
                        self.editor.handle(Key::Text(ch));
                    }
                    self.interaction.term_all = false;
                }
                _ => {
                    if self.interaction.term_all
                        && matches!(key, Key::Text(_) | Key::Delete | Key::Backspace)
                    {
                        self.editor.line.clear();
                        self.editor.cursor = 0;
                    }
                    self.interaction.term_all = false;
                    return false;
                }
            },
            Key::Find if self.wm.active() != Some(App::Files) => self.toggle_search(),
            _ => return false,
        }
        true
    }

    pub(super) fn interact(&mut self, p: Pointer, last: Pointer) -> Option<Option<Rect>> {
        let (x, y, b) = (p.x, p.y, self.bounds);
        let down = p.buttons & 1 != 0 && last.buttons & 1 == 0;
        let right = p.buttons & 2 != 0 && last.buttons & 2 == 0;
        let old = self.interaction.point;
        self.interaction.point = (x, y);
        if let Some(m) = &mut self.interaction.menu {
            let idx = if m.r.contains(x, y) && y >= m.r.y + 7 {
                Some(((y - m.r.y - 7) / 29) as usize).filter(|&i| i < m.items.len())
            } else {
                None
            };
            if down {
                let menu = self.interaction.menu.take()?;
                if let Some(i) = idx {
                    self.invoke(menu, i);
                }
                return Some(Some(b));
            }
            if !right {
                if let Some(i) = idx.filter(|&i| m.items[i].ends_with('>') && x > m.r.right() - 35)
                {
                    let (target, rx, ry) = (m.target, m.r.right(), m.r.y + i as i32 * 29);
                    self.popup(target, rx, ry, true);
                    return Some(Some(b));
                }
                let dirty = if m.hover != idx { Some(m.r) } else { None };
                m.hover = idx;
                return Some(dirty);
            }
        }
        if self.wm.drag.is_some() || self.dock.busy() {
            return None;
        }
        let window = self
            .wm
            .windows
            .iter()
            .enumerate()
            .rev()
            .find(|(_, w)| !w.hidden && w.rect.contains(x, y))
            .map(|(i, w)| (i, w.app, w.rect));
        if p.wheel != last.wheel {
            if let Some((_, App::Web, r)) = window {
                self.files.web.wheel(p.wheel > last.wheel);
                return Some(Some(r));
            }
            if let Some((_, App::Files, r)) = window {
                self.files.wheel(r, p.wheel > last.wheel, self.dock.still);
                return Some(Some(r));
            }
        }
        if let Some(d) = self.interaction.drag {
            let released = p.buttons & 1 == 0;
            if released {
                self.interaction.drag = None;
            }
            match d {
                Drag::Edge(r, ax, ay, edge) => {
                    let old = self.wm.front()?.rect;
                    self.wm.resize(b, r, x - ax, y - ay, edge);
                    if !released {
                        return Some(Some(old.union(self.wm.front()?.rect).pad(22)));
                    }
                    serial::send("EDGE RESIZE\n");
                }
                Drag::Box(ax, ay) => {
                    let a = area(ax, ay, (x, y));
                    self.files.picked = self.interaction.origin.clone();
                    self.interaction.apps.clear();
                    for (i, e) in self.files.fs.list(ROOT).enumerate() {
                        if overlaps(a, self.files.place(b, i, e.id))
                            && !self.files.picked.contains(&e.id)
                        {
                            self.files.picked.push(e.id);
                        }
                    }
                    for (i, &app) in SHORT.iter().enumerate() {
                        if overlaps(a, self.app_rect(i)) {
                            self.interaction.apps.push(app);
                        }
                    }
                    if released {
                        let _ = writeln!(
                            serial::Log,
                            "BOX SELECT {}",
                            self.files.picked.len() + self.interaction.apps.len()
                        );
                    } else {
                        let mut dirty = Rect::new(ax.min(x).min(old.0), ay.min(y).min(old.1), 0, 0);
                        dirty.w = ax.max(x).max(old.0) - dirty.x + 1;
                        dirty.h = ay.max(y).max(old.1) - dirty.y + 1;
                        return Some(Some(
                            Rect::new(dirty.x - 112, dirty.y - 80, dirty.w + 224, dirty.h + 160)
                                .intersect(b),
                        ));
                    }
                }
                Drag::Pick(ax, ay, target, desktop) => {
                    if !released {
                        return Some(Some(
                            Rect::new(
                                x.min(old.0) - 92,
                                y.min(old.1) - 68,
                                (x - old.0).abs() + 184,
                                (y - old.1).abs() + 136,
                            )
                            .intersect(b),
                        ));
                    }
                    if (ax - x).abs().max((ay - y).abs()) < 5 {
                        if self.interaction.ctrl || self.interaction.shift {
                            return Some(Some(b));
                        }
                        match target {
                            Target::App(a) => {
                                let now = crate::timer::ticks();
                                if self
                                    .interaction
                                    .last
                                    .is_some_and(|(v, t)| a == v && now.saturating_sub(t) <= 55)
                                {
                                    self.wm.launch(a, b);
                                    self.interaction.desktop = false;
                                    self.interaction.last = None;
                                } else {
                                    self.interaction.last = Some((a, now));
                                }
                            }
                            Target::File(id) => {
                                if let Some(a) = self.files.double(id) {
                                    self.wm.launch(a, b);
                                    self.interaction.desktop = false;
                                } else if !self.files.feedback().is_empty() {
                                    self.notify(self.files.feedback().into());
                                }
                            }
                            _ => {}
                        }
                    } else if y >= 30 && y < super::dock::area(b).y {
                        let dest = match window {
                            Some((_, App::Files, r)) if y >= r.y + 100 => {
                                self.files.hit(r, x, y).or(Some(self.files.dir))
                            }
                            None => match self.icon_target(x, y) {
                                Target::File(id) if !self.files.picked.contains(&id) => Some(id),
                                _ => Some(ROOT),
                            },
                            _ => None,
                        };
                        if dest == Some(ROOT) && desktop {
                            let (w, h) = self.files.grid_size();
                            let snap = |r: Rect| {
                                let mut px = r.x + x - ax;
                                let mut py = r.y + y - ay;

                                if self.files.grid {
                                    let right = b.w - 4 - w;
                                    px = right - ((right - px + w / 2) / w) * w;
                                    py = 42 + ((py - 42 + h / 2) / h) * h;
                                }
                                Rect::new(px.clamp(0, b.w - w), py.clamp(30, b.h - 76 - h), w, h)
                            };
                            for (i, e) in self.files.fs.list(ROOT).enumerate() {
                                if self.files.picked.contains(&e.id) {
                                    let r = snap(self.files.place(b, i, e.id));
                                    self.files.positions.retain(|v| v.0 != e.id);
                                    self.files.positions.push((e.id, r.x, r.y));
                                }
                            }
                            for (i, a) in SHORT.iter().enumerate() {
                                if self.interaction.apps.contains(a) {
                                    self.prefs.app_positions[i] = Some(snap(self.app_rect(i)));
                                }
                            }
                            serial::send("ICONS MOVED\n");
                        } else if let Some(id) = dest.filter(|_| !self.files.picked.is_empty()) {
                            if self
                                .files
                                .fs
                                .transfer(&self.files.picked, id, false)
                                .is_ok()
                            {
                                self.files.picked.clear();
                                self.files.reset_selection();
                            } else {
                                self.notify("Bu konuma taşınamaz.".into());
                            }
                        } else {
                            self.notify("Geçersiz hedef".into());
                        }
                    }
                }
            }
            return Some(Some(b));
        }
        if !down && !right {
            return None;
        }
        self.interaction.desktop = false;
        if self.menu.is_some() || self.search.is_some() || y < super::menu_bar::HEIGHT {
            return None;
        }
        if let Some(a) = self.dock.hit(b, x, y).filter(|_| !self.wm.fullscreen()) {
            if right {
                self.popup(Target::App(a), x, y, false);
                return Some(Some(b));
            }
            return None;
        }
        if !self.wm.fullscreen() && self.dock.trash_hit(b, x, y) {
            self.bin();
            return Some(Some(b));
        }
        let target = if let Some((index, a, r)) = window {
            let edge = i32::from(x < r.x + 5)
                + 2 * i32::from(x >= r.right() - 5)
                + 4 * i32::from(y < r.y + 5)
                + 8 * i32::from(y >= r.bottom() - 5);
            if down && edge != 0 && !self.wm.windows[index].is_full() {
                self.wm.focus(index);
                self.interaction.drag = Some(Drag::Edge(r, x, y, edge));
                return Some(Some(b));
            }
            if a == App::Files && !self.files.pending() {
                if let Some(id) = self.files.hit(r, x, y) {
                    self.wm.focus(index);
                    Target::File(id)
                } else if right {
                    Target::App(a)
                } else {
                    return None;
                }
            } else if right {
                Target::App(a)
            } else {
                return None;
            }
        } else {
            self.interaction.desktop = true;
            self.icon_target(x, y)
        };
        let ctrl = self.interaction.ctrl;
        let shift = self.interaction.shift;
        let desk = self.interaction.desktop;
        if right {
            let t = match target {
                Target::File(id)
                    if !self.files.fs.inside(id, BIN)
                        && self.files.fs.stat(id).is_ok_and(|e| e.directory) =>
                {
                    Target::Folder(id)
                }
                _ => target,
            };
            self.popup(t, x, y, false);
            return Some(Some(b));
        }
        if !ctrl
            && !shift
            && !matches!(target,Target::File(id) if self.files.picked.contains(&id))
            && !matches!(target,Target::App(a) if self.interaction.apps.contains(&a))
        {
            self.files.picked.clear();
            self.interaction.apps.clear();
        }
        match target {
            Target::Desk => {
                self.interaction.origin = self.files.picked.clone();
                self.interaction.drag = Some(Drag::Box(x, y));
                return Some(Some(b));
            }
            Target::App(a) => {
                if shift {
                    self.interaction.apps = SHORT.to_vec();
                } else if ctrl && self.interaction.apps.contains(&a) {
                    self.interaction.apps.retain(|v| *v != a);
                } else if !self.interaction.apps.contains(&a) {
                    self.interaction.apps.push(a);
                }
            }
            Target::File(id) => self.files.choose(id, desk, ctrl, shift),
            Target::Folder(_) => {}
        }
        self.interaction.drag = Some(Drag::Pick(x, y, target, desk));
        Some(Some(b))
    }
    pub(super) fn draw_selection(&self, c: &mut Canvas<'_>) {
        if let Some(Drag::Box(x, y)) = self.interaction.drag {
            let a = area(x, y, self.interaction.point);
            c.round(a, 0, 0xffffff, 41);
            for r in [
                Rect::new(a.x, a.y, a.w, 1),
                Rect::new(a.x, a.bottom() - 1, a.w, 1),
                Rect::new(a.x, a.y, 1, a.h),
                Rect::new(a.right() - 1, a.y, 1, a.h),
            ] {
                c.round(r, 0, 0xffffff, 140);
            }
        }
    }
    pub(super) fn overlay(&self, c: &mut Canvas<'_>, t: Theme) {
        if let Some(Drag::Pick(ax, ay, target, _)) = self.interaction.drag {
            let (x, y) = self.interaction.point;
            if (x - ax).abs().max((y - ay).abs()) >= 5 {
                let a = match target {
                    Target::App(v) => v,
                    Target::File(id) => self
                        .files
                        .fs
                        .stat(id)
                        .map_or(App::Files, super::files::file_icon),
                    _ => App::Files,
                };
                c.round(Rect::new(x - 16, y - 25, 98, 50), 12, t.glass, 176);
                icon(c, a, Rect::new(x - 10, y - 20, 40, 40));
                label(
                    c,
                    x + 42,
                    y - 8,
                    &format!("{}", self.files.picked.len() + self.interaction.apps.len()),
                    t.ink,
                );
            }
        }
        if self.interaction.switch_until != 0 && !self.wm.windows.is_empty() {
            let n = self.wm.windows.len() as i32;
            let step = ((self.bounds.w - 80) / n).min(66);
            let b = Rect::new(
                (self.bounds.w - step * n) / 2 - 12,
                self.bounds.h / 2 - 52,
                n * step + 24,
                104,
            );
            c.shadow(b, 18, 12);
            c.lens(b, 18, t.glass, |_| 0);
            c.round(b, 18, t.glass, 212);
            for (i, w) in self.wm.windows.iter().enumerate() {
                let x = b.x + 12 + i as i32 * step;
                if self.wm.front().is_some_and(|f| core::ptr::eq(w, f)) {
                    c.round(Rect::new(x, b.y + 10, step, 58), 10, t.accent, 115);
                }
                icon(c, w.app, Rect::new(x + (step - 42) / 2, b.y + 18, 42, 42));
            }
            center(
                c,
                b.x + b.w / 2,
                b.y + 76,
                self.wm.active().map_or("", App::title),
                t.ink,
                Face::Small,
            );
        }
        if let Some((s, _)) = &self.interaction.notice {
            let b = Rect::new((self.bounds.w - 480) / 2, 42, 480, 36);
            c.shadow(b, 14, 9);
            c.lens(b, 14, t.glass, |_| 0);
            c.round(b, 14, t.glass, 208);
            c.clipped(b, |c| center(c, b.x + 240, b.y + 10, s, t.ink, Face::Body));
        }
        if let Some(m) = &self.interaction.menu {
            let r = m.r;
            c.shadow(r, 15, 14);
            c.lens(r, 15, t.glass, |_| 0);
            c.round(r, 15, t.ink, 54);
            c.round(r.pad(-1), 14, t.glass, 219);
            for (i, &name) in m.items.iter().enumerate() {
                let y = r.y + 7 + i as i32 * 29;
                if m.hover == Some(i) {
                    c.round(
                        Rect::new(r.x + 6, y, r.w - 12, 28),
                        8,
                        crate::graphics::color::mix(t.accent, 0x0052be, 160),
                        244,
                    );
                } else if matches!(
                    name,
                    "Kes" | "Özellikler" | "Simgeleri düzenle" | "Masaüstü ayarları"
                ) {
                    c.round(Rect::new(r.x + 12, y, r.w - 24, 1), 0, t.ink, 34);
                }
                let glyph: usize = match name {
                    "Kopyala" => 1,
                    "Kes" => 2,
                    "Yapıştır" => 3,
                    "Sil" | "Çöp Kutusu" => 4,
                    "Yeniden adlandır" => 5,
                    "Görünüm  >" | "Simgeleri düzenle" | "Izgaraya hizala" => 6,
                    "Yenile" | "Geri yükle" => 7,
                    "Özellikler" => 8,
                    "Dock'tan kaldır" | "Dock'a sabitle" => 9,
                    "Yeni klasör" => 10,
                    "Yeni metin belgesi" => 11,
                    "Masaüstü ayarları" | "Dock ayarları" => 12,
                    "Duvar kâğıdını değiştir" | "Duvar kâğıdı yap" => 13,
                    _ => 0,
                };
                static MASK: &[u8; 14 * 324] = include_bytes!("../../build/menu.mask");
                let ink = if m.hover == Some(i) { 0xffffff } else { t.ink };
                for (k, &alpha) in MASK[glyph * 324..(glyph + 1) * 324].iter().enumerate() {
                    if alpha != 0 {
                        c.blend(
                            r.x + 12 + (k % 18) as i32,
                            y + 5 + (k / 18) as i32,
                            ink,
                            alpha,
                        );
                    }
                }
                label(
                    c,
                    r.x + 40,
                    y + 6,
                    name,
                    if m.hover == Some(i) { 0xffffff } else { t.ink },
                );
            }
        }
    }
}

impl Interaction {
    pub(super) fn dismiss(&mut self) {
        self.desktop = false;
        self.menu = None;
        self.drag = None;
        self.switch_until = 0;
    }
}
