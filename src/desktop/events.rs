use super::{
    menu_bar::Menu,
    window_manager::{App, APPS},
    Desktop,
};
use crate::{graphics::canvas::Rect, mouse::Pointer, ui::button};

pub fn choices(r: Rect, i: i32) -> Rect {
    Rect::new(r.x + 22 + i * 198, r.y + 85, 186, 106)
}

impl Desktop<'_> {
    pub(super) fn window_action(&mut self, index: usize) {
        if index == 2 && self.wm.active().is_some_and(|a| !self.files.close(a)) {
            return;
        }
        self.wm.action(index, self.bounds)
    }
    pub(super) fn search_open(&mut self, hit: super::search::Hit) {
        match hit {
            super::search::Hit::App(a) => self.wm.launch(a, self.bounds),
            super::search::Hit::File(id) => {
                self.files.locate(id);
                self.open_item(id, false);
            }
        }
    }
    pub fn toggle_search(&mut self) {
        self.menu = None;
        self.search = if self.search.is_some() {
            None
        } else {
            Some(super::search::Search::new(&self.files.fs))
        };
    }
    pub fn click(&mut self, p: Pointer, sys: &mut crate::system::System) {
        let (x, y, b) = (p.x, p.y, self.bounds);
        if y < super::menu_bar::HEIGHT && !self.wm.fullscreen() {
            if (b.w - 130..b.w - 100).contains(&x) {
                self.toggle_search();
                return;
            }
            self.search = None;
            if (b.w - 196..b.w - 162).contains(&x) {
                self.menu = None;
                self.session.toggle();
                return;
            }
            if x >= b.w - 100 {
                self.wm.launch(App::Clock, b);
                self.menu = None;
                return;
            }
            if (b.w - 162..b.w - 130).contains(&x) {
                self.menu = if self.menu == Some(Menu::Controls) {
                    None
                } else {
                    Some(Menu::Controls)
                };
                return;
            }
            let next = Menu::hit(x, self.wm.active());
            self.menu = if next == self.menu { None } else { next };
            return;
        }
        if let Some(search) = self.search.take() {
            if let Some(app) = search.hit(b, x, y) {
                self.search_open(app)
            } else if super::search::Search::bar(b).contains(x, y) {
                self.search = Some(search)
            }
            return;
        }
        if let Some(menu) = self.menu.take() {
            if menu == Menu::Controls {
                self.control_click(x, y);
                return;
            }
            if let Some(i) = menu.item(x, y) {
                match menu {
                    Menu::File(app, _) => {
                        if let Some(next) = self.files.action(app, i) {
                            self.wm.launch(next, b)
                        }
                    }
                    Menu::Edit(app, _) => {
                        use crate::keyboard::Key;
                        self.files
                            .key(app, [Key::Cut, Key::Copy, Key::Paste, Key::SelectAll][i]);
                    }
                    Menu::View(_) => {
                        self.workspace_key(crate::keyboard::Key::Shell(i as u8));
                    }
                    Menu::Help(_) => self
                        .wm
                        .launch(if i == 0 { App::About } else { App::Info }, b),
                    Menu::Controls => {}
                    Menu::Apps if i < APPS.len() => self.wm.launch(APPS[i], b),
                    Menu::Apps => {
                        self.workspace_key(crate::keyboard::Key::Shell((i - APPS.len()) as u8));
                    }
                    Menu::Window if i == 3 => self.wm.full(b),
                    Menu::Window => self.window_action(i),
                }
            }
            return;
        }
        if let Some(a) = self.dock.hit(b, x, y).filter(|_| !self.wm.fullscreen()) {
            self.dock.press(a, x, y);
            return;
        }
        if let Some((index, w)) = self
            .wm
            .windows
            .iter()
            .enumerate()
            .rev()
            .find(|(_, w)| !w.hidden && w.rect.contains(x, y))
        {
            let (a, r) = (w.app, w.rect);
            self.wm.focus(index);
            if let Some(i) = button::controls(r).iter().position(|r| r.contains(x, y)) {
                if i == 2 && a == App::Web {
                    self.wm.full(b)
                } else {
                    self.window_action([2, 0, 1][i])
                }
            } else if y < r.y + 32 && !self.wm.fullscreen() {
                self.wm.drag = Some((x - r.x, y - r.y))
            } else if let App::Tool(n) = a {
                self.tool_click(n, x, y, sys);
            } else if a == App::Web {
                self.files.web.click(&self.files.fs, r, x, y);
            } else if a == App::Photos && self.files.video.is_none() {
                if let Some(gallery) = self.wm.gallery_mut() {
                    gallery.click(
                        Rect::new(r.x + 1, r.y + 32, r.w - 2, r.h - 33),
                        x,
                        y,
                        &self.files.fs,
                    );
                }
            } else if a == App::Tasks {
                self.task_click(r, x, y)
            } else if matches!(a, App::Files | App::Text) {
                if let Some(next) = self.files.click(a, r, x, y) {
                    self.wm.launch(next, b)
                }
            } else if matches!(a, App::Folders | App::Launcher) {
                if let Some(next) = self.library.click(a, r, x, y) {
                    self.wm.launch(next, b)
                }
            } else if a == App::Settings {
                self.preference_click(r, x, y);
                if Rect::new(r.x + 22, r.y + 199, 384, 29).contains(x, y) {
                    self.prefs.wall = None;
                    self.prefs.dawn = true;
                    self.recache = true;
                    crate::serial::send("DAWN SELECTED\n");
                }
                for i in 0..2 {
                    if choices(r, i).contains(x, y) {
                        self.theme = i as usize;
                        self.prefs.dawn = false;
                        self.prefs.wall = None;
                        self.recache = true;
                    }
                }
            }
            return;
        }

        for (i, a) in [App::Folders, App::Launcher].into_iter().enumerate() {
            if self.app_rect(i).contains(x, y) {
                self.wm.launch(a, b)
            }
        }
    }
}
