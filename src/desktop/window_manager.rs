use super::dock;
use crate::{graphics::canvas::Rect, serial};
use alloc::vec::Vec;
use core::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum App {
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
}
pub const APPS: [App; 11] = [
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
];
impl App {
    pub fn title(self) -> &'static str {
        match self {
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
    pub app: App,
    pub rect: Rect,
    pub hidden: bool,
    restore: Option<Rect>,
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
    pub fn active(&self) -> Option<App> {
        self.front().map(|w| w.app)
    }
    pub fn open(&self, a: App) -> bool {
        self.windows.iter().any(|w| w.app == a)
    }
    pub fn launch(&mut self, a: App, b: Rect) {
        let area = work(b);
        let mut w = if let Some(i) = self.windows.iter().position(|w| w.app == a) {
            self.windows.remove(i)
        } else {
            let (width, height) = if matches!(
                a,
                App::Folders | App::Photos | App::Launcher | App::Files | App::Text | App::Tasks
            ) {
                (760, 460)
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
                app: a,
                rect: Rect::new(x, y, width, height),
                hidden: false,
                restore: None,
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
                if let Some(old) = w.restore.take() {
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
    pub fn move_to(&mut self, x: i32, y: i32, b: Rect) {
        if let (Some((dx, dy)), Some(w)) = (self.drag, self.windows.last_mut()) {
            let r = work(b);
            w.rect.x = (x - dx).clamp(r.x, r.right() - w.rect.w);
            w.rect.y = (y - dy).clamp(r.y, r.bottom() - w.rect.h);
        }
    }
}
