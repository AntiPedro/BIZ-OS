use super::dock;
use crate::{graphics::canvas::Rect, serial};
use alloc::vec::Vec;
use core::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum App {
    Tool(usize),
    Terminal,
    About,
    Info,
    Settings,
    Folders,
    Launcher,
    Clock,
    Photos,
    Files,
    Text,
    Tasks,
    Web,
}
pub const APPS: [App; 12] = [
    App::Terminal,
    App::About,
    App::Info,
    App::Settings,
    App::Folders,
    App::Launcher,
    App::Clock,
    App::Photos,
    App::Files,
    App::Text,
    App::Tasks,
    App::Web,
];
impl App {
    pub fn title(self) -> &'static str {
        match self {
            Self::Tool(n) => super::tools::NAMES[n],
            Self::Web => "Bız Web",
            Self::Tasks => "Görev Yöneticisi",
            Self::Files => "Dosyalar",
            Self::Text => "Bız Text",
            Self::Folders => "Klasörler",
            Self::Launcher => "Uygulamalar",
            Self::Clock => "Saat",
            Self::Photos => "Fotoğraflar",
            Self::Terminal => "Bız Terminal",
            Self::About => "Sistem Hakkında",
            Self::Info => "Sistem Bilgileri",
            Self::Settings => "Ayarlar",
        }
    }
}
pub struct Window {
    pub(super) gallery: super::gallery::Gallery,
    pub app: App,
    pub rect: Rect,
    pub hidden: bool,
    restore: Option<Rect>,
    full: Option<Rect>,
}
impl Window {
    pub fn is_full(&self) -> bool {
        self.full.is_some()
    }
}
#[derive(Default)]
pub struct Manager {
    pub windows: Vec<Window>,
    pub drag: Option<(i32, i32)>,
}
pub fn work(b: Rect) -> Rect {
    Rect::new(6, 38, b.w - 12, dock::area(b).y - 46)
}
impl Manager {
    pub fn front(&self) -> Option<&Window> {
        self.windows.iter().rev().find(|w| !w.hidden)
    }
    pub(super) fn gallery_mut(&mut self) -> Option<&mut super::gallery::Gallery> {
        self.windows
            .iter_mut()
            .rev()
            .find(|w| !w.hidden && w.app == App::Photos)
            .map(|w| &mut w.gallery)
    }
    pub fn active(&self) -> Option<App> {
        self.front().map(|w| w.app)
    }
    pub fn open(&self, a: App) -> bool {
        self.windows.iter().any(|w| w.app == a)
    }
    pub fn launch(&mut self, a: App, b: Rect) {
        self.show(a, b, false);
    }
    fn show(&mut self, a: App, b: Rect, new: bool) {
        if self.windows.len() >= 32 && (new || !self.open(a)) {
            return;
        }
        let area = work(b);
        let mut w = if let Some(i) = self.windows.iter().rposition(|w| w.app == a && !new) {
            self.windows.remove(i)
        } else {
            let (width, height) = if a == App::Photos && area.w >= 1200 {
                (1250, 782)
            } else if a == App::Files && area.w >= 1200 {
                (1004, 668)
            } else if matches!(
                a,
                App::Web
                    | App::Folders
                    | App::Photos
                    | App::Launcher
                    | App::Files
                    | App::Text
                    | App::Tasks
                    | App::Settings
            ) {
                (760, 460)
            } else if matches!(a, App::Tool(_)) {
                (560, 448)
            } else if a == App::Terminal {
                (680, 420)
            } else {
                (430, 266)
            };
            let (width, height) = (width.min(area.w), height.min(area.h));
            let shift = self.windows.len() as i32 * 22;
            let x = ((b.w - width) / 2 + shift).min(area.right() - width);
            let y = (area.y + (area.h - height) / 2 + shift).min(area.bottom() - height);
            Window {
                gallery: Default::default(),
                app: a,
                rect: Rect::new(x, y, width, height),
                hidden: false,
                restore: None,
                full: None,
            }
        };
        w.hidden = false;
        let _ = writeln!(
            serial::Log,
            "FOCUS {a:?} {} {} {} {}",
            w.rect.x,
            w.rect.y,
            w.rect.w,
            w.rect.h
        );
        self.windows.push(w);
    }
    pub fn action(&mut self, index: usize, b: Rect) {
        let Some(i) = self.windows.iter().rposition(|w| !w.hidden) else {
            return;
        };
        let w = &mut self.windows[i];
        match index {
            0 => {
                w.hidden = true;
                serial::send("MINIMIZED\n")
            }
            1 => {
                if let Some(old) = w.full.take() {
                    w.rect = old;
                } else if let Some(old) = w.restore.take() {
                    w.rect = old
                } else {
                    w.restore = Some(w.rect);
                    w.rect = work(b)
                }
                serial::send("RESIZED\n")
            }
            2 => {
                self.windows.remove(i);
                serial::send("CLOSED\n")
            }
            _ => {}
        }
    }
    pub fn focus(&mut self, i: usize) {
        if i >= self.windows.len() {
            return;
        }
        let mut w = self.windows.remove(i);
        w.hidden = false;
        let _ = writeln!(
            serial::Log,
            "FOCUS {:?} {} {} {} {}",
            w.app,
            w.rect.x,
            w.rect.y,
            w.rect.w,
            w.rect.h
        );
        self.windows.push(w);
    }
    pub fn duplicate(&mut self, b: Rect) {
        if let Some(a @ (App::Clock | App::Info | App::Photos | App::About)) = self.active() {
            if self.windows.len() < 12 {
                self.show(a, b, true);
            }
        }
    }
    pub fn cycle(&mut self, _b: Rect) {
        if self.windows.len() > 1 {
            if let Some(i) = self.windows.iter().rposition(|w| !w.hidden) {
                let w = self.windows.remove(i);
                self.windows.insert(0, w);
            }
            self.focus(self.windows.len() - 1);
        }
    }
    pub fn fullscreen(&self) -> bool {
        self.front().is_some_and(|w| w.full.is_some())
    }
    pub fn full(&mut self, b: Rect) {
        if let Some(w) = self.windows.iter_mut().rev().find(|w| !w.hidden) {
            if let Some(old) = w.full.take() {
                w.rect = old;
            } else {
                w.full = Some(w.rect);
                w.rect = b;
            }
            serial::send("FULLSCREEN TOGGLE\n");
        }
    }
    pub fn resize(&mut self, b: Rect, r: Rect, dx: i32, dy: i32, edge: i32) {
        let a = work(b);
        if let Some(w) = self.windows.last_mut() {
            let (mw, mh) = match w.app {
                App::Files | App::Tasks | App::Settings => (748, 448),
                App::Launcher | App::Folders => (640, 446),
                App::Tool(_) => (510, 438),
                App::Terminal => (500, 310),
                _ => (424, 250),
            };
            let mw = mw.min(r.w);
            let mh = mh.min(r.h);
            let mut next = r;
            if edge & 1 != 0 {
                next.x = (r.x + dx).clamp(a.x, r.right() - mw);
                next.w = r.right() - next.x;
            }
            if edge & 2 != 0 {
                next.w = (r.w + dx).clamp(mw, a.right() - r.x);
            }
            if edge & 4 != 0 {
                next.y = (r.y + dy).clamp(a.y, r.bottom() - mh);
                next.h = r.bottom() - next.y;
            }
            if edge & 8 != 0 {
                next.h = (r.h + dy).clamp(mh, a.bottom() - r.y);
            }
            w.rect = next;
            w.restore = None;
        }
    }
    pub fn reflow(&mut self, b: Rect) {
        let a = work(b);
        for w in &mut self.windows {
            for r in core::iter::once(&mut w.rect)
                .chain(w.restore.iter_mut())
                .chain(w.full.iter_mut())
            {
                r.w = r.w.min(a.w);
                r.h = r.h.min(a.h);
                r.x = r.x.clamp(a.x, a.right() - r.w);
                r.y = r.y.clamp(a.y, a.bottom() - r.h);
            }
            if w.full.is_some() {
                w.rect = b;
            }
        }
    }
    pub fn snap(&mut self, b: Rect, x: i32, y: i32) -> bool {
        let a = work(b);
        let Some(w) = self.windows.iter_mut().rev().find(|w| !w.hidden) else {
            return false;
        };
        if w.is_full() || (x > 4 && x < b.w - 5 && y > 4) {
            return false;
        }
        let half = (a.w - 6) / 2;
        if y > 4
            && half
                < match w.app {
                    App::Settings | App::Tasks | App::Files => 748,
                    App::Launcher | App::Folders => 640,
                    App::Tool(_) => 510,
                    App::Terminal => 500,
                    _ => 424,
                }
        {
            return false;
        }
        w.restore.get_or_insert(w.rect);
        w.rect = if y <= 4 {
            a
        } else {
            Rect::new(if x <= 4 { a.x } else { a.right() - half }, a.y, half, a.h)
        };
        true
    }
    pub fn move_to(&mut self, x: i32, y: i32, b: Rect) {
        if let (Some((dx, dy)), Some(w)) = (self.drag, self.windows.last_mut()) {
            if w.full.is_some() {
                return;
            }
            let r = work(b);
            w.rect.x = (x - dx).clamp(r.x, r.right() - w.rect.w);
            w.rect.y = (y - dy).clamp(r.y, r.bottom() - w.rect.h);
            if w.rect.x - r.x < 9 {
                w.rect.x = r.x;
            } else if r.right() - w.rect.right() < 9 {
                w.rect.x = r.right() - w.rect.w;
            }
            if w.rect.y - r.y < 9 {
                w.rect.y = r.y;
            } else if r.bottom() - w.rect.bottom() < 9 {
                w.rect.y = r.bottom() - w.rect.h;
            }
        }
    }
}
