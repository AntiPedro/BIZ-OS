use super::{
    dock::{self, Dock},
    events::shortcut,
    menu_bar::{self, Menu},
    theme::{self, THEMES},
    window_manager::{App, Manager},
};
use crate::{
    commands,
    editor::Editor,
    graphics::{
        self,
        canvas::{Canvas, Rect},
        cursor,
    },
    input::{Event, Input},
    memory::Frames,
    mouse::Pointer,
    serial,
    system::System,
    terminal::Terminal,
    timer,
    ui::{icon::icon, label::center},
};
use core::fmt::Write;

pub(super) struct Desktop<'a> {
    pub(super) tasks: super::tasks::Tasks,
    pub(super) files: super::files::Files,
    pub(super) library: super::library::Library,
    pub(super) bounds: Rect,
    pub(super) wm: Manager,
    pub(super) search: Option<super::search::Search>,
    pub(super) menu: Option<Menu>,
    pub(super) theme: usize,
    pub(super) recache: bool,
    pub(super) term: Terminal<'a>,
    pub(super) editor: Editor,
    pub(super) ram: u64,
    pub(super) free: u64,
    pub(super) mouse: bool,
    pub(super) dock: Dock,
    hover: Option<App>,
    pub(super) time: Option<(u8, u8, u8)>,
}
impl Desktop<'_> {
    fn paint(&self, c: &mut Canvas<'_>, dirty: Rect) {
        let t = THEMES[self.theme];
        c.clipped(dirty, |c| {
            c.restore(dirty);
            for (i, app) in [App::Folders, App::Launcher].into_iter().enumerate() {
                let r = shortcut(self.bounds, i as i32);
                let x = r.x + r.w / 2;
                let side = (self.bounds.w / 22).clamp(36, 48);
                icon(c, app, Rect::new(x - side / 2, r.y, side, side));
                let face = graphics::font::Face::Small;
                center(c, x + 1, r.y + side + 6, app.title(), 0x131b2c, face);
                center(c, x, r.y + side + 5, app.title(), t.ink, face);
            }
            self.files.icons(c);
            for w in &self.wm.windows {
                if !w.hidden
                    && w.rect.x - 16 < dirty.right()
                    && w.rect.right() + 16 > dirty.x
                    && w.rect.y - 16 < dirty.bottom()
                    && w.rect.bottom() + 22 > dirty.y
                {
                    self.window(c, w, t);
                }
            }
            if let Some(search) = &self.search {
                search.draw(c);
            }
            if dirty.bottom() >= dock::area(self.bounds).y - 90 {
                self.dock.draw(c, &self.wm, t, self.hover);
            }
            menu_bar::draw(c, &self.wm, t, self.menu, self.time, self.free);
            if self.menu == Some(Menu::Controls) {
                self.controls(c, t)
            }
        });
        c.present(dirty);
    }
    fn pointer(&mut self, p: Pointer, last: Pointer) -> Option<Rect> {
        self.hover = self.dock.hit(self.bounds, p.x, p.y);
        if let Some(launch) = self.dock.gesture(self.bounds, p) {
            self.hover = self.dock.hit(self.bounds, p.x, p.y);
            if let Some(app) = launch {
                self.wm.launch(app, self.bounds);
                return Some(self.bounds);
            }
            let tray = dock::area(self.bounds);
            return Some(Rect::new(0, tray.y - 90, self.bounds.w, tray.h + 100));
        }
        if p.buttons & 1 != 0 && last.buttons & 1 == 0 {
            self.click(p);
            return Some(self.bounds);
        }
        if p.buttons & 1 == 0 {
            if self.wm.drag.take().is_some() {
                if let Some(w) = self.wm.front() {
                    let _ = writeln!(serial::Log, "DROPPED {} {}", w.rect.x, w.rect.y);
                }
            }
        } else if self.wm.drag.is_some() {
            let old = self.wm.front()?.rect;
            self.wm.move_to(p.x, p.y, self.bounds);
            let new = self.wm.front()?.rect;
            let x = old.x.min(new.x) - 16;
            let y = old.y.min(new.y) - 16;
            return Some(Rect::new(
                x,
                y,
                old.right().max(new.right()) - x + 16,
                old.bottom().max(new.bottom()) - y + 22,
            ));
        }
        None
    }
}

pub fn run(
    c: &mut Canvas<'_>,
    mut term: Terminal<'_>,
    input: &mut Input,
    sys: &mut System,
    frames: &mut Frames,
) -> ! {
    let bounds = c.bounds;
    term.windowed();
    let mut d = Desktop {
        bounds,
        wm: Manager::default(),
        tasks: Default::default(),
        files: Default::default(),
        library: Default::default(),
        menu: None,
        search: None,
        theme: 0,
        recache: false,
        term,
        editor: Editor::default(),
        ram: frames.mapped,
        free: frames.usable - frames.used,
        mouse: input.mouse.id.is_some(),
        dock: Dock::default(),
        hover: None,
        time: crate::scheduler::time(),
    };
    let mut pointer = input.mouse.state;
    theme::wallpaper(c, THEMES[0]);
    d.paint(c, bounds);
    cursor::draw(c, pointer);
    serial::send("DESKTOP READY\n");
    let mut last_tick = timer::ticks();
    loop {
        sys.service();
        let mut dirty = None;
        let mut moved = false;
        let mut ready = false;
        let editing = d.menu.is_none()
            && d.search.is_none()
            && matches!(d.wm.active(), Some(App::Text | App::Files));
        input.text_layout(editing && d.files.tr);
        match input.poll() {
            Some(Event::Pointer(p)) => {
                cursor::erase(c, pointer);
                dirty = d.pointer(p, pointer);
                pointer = p;
                moved = true;
            }
            Some(Event::Key(crate::keyboard::Key::Search)) => {
                d.toggle_search();
                dirty = Some(bounds);
            }
            Some(Event::Key(crate::keyboard::Key::Layout)) if editing => {
                d.files.tr = !d.files.tr;
                dirty = Some(bounds);
            }
            Some(Event::Key(crate::keyboard::Key::Escape)) => {
                if d.menu.is_none() && d.search.is_none() {
                    if let Some(app @ (App::Files | App::Text)) = d.wm.active() {
                        d.files.key(app, crate::keyboard::Key::Escape);
                    }
                }
                d.menu = None;
                d.search = None;
                dirty = Some(bounds);
            }
            Some(Event::Key(crate::keyboard::Key::LaunchTerminal)) => {
                d.search = None;
                d.menu = None;
                d.wm.launch(App::Terminal, bounds);
                dirty = Some(bounds);
                ready = true;
            }
            Some(Event::Key(key)) if d.search.is_some() => {
                if let Some(app) = d.search.as_mut().and_then(|s| s.key(key)) {
                    d.search = None;
                    d.wm.launch(app, bounds);
                }
                dirty = Some(bounds);
            }
            Some(Event::Key(key))
                if d.menu.is_none() && matches!(d.wm.active(), Some(App::Files | App::Text)) =>
            {
                if let Some(active) = d.wm.active() {
                    if let Some(app) = d.files.key(active, key) {
                        d.wm.launch(app, bounds);
                    }
                    if core::mem::take(&mut d.files.close_requested) {
                        d.wm.action(2, bounds);
                    }
                    dirty = if active == App::Text
                        && d.wm.active() == Some(active)
                        && !matches!(
                            key,
                            crate::keyboard::Key::Enter | crate::keyboard::Key::Save
                        ) {
                        d.wm.front().map(|w| w.rect)
                    } else {
                        Some(bounds)
                    };
                }
            }
            Some(Event::Key(key))
                if d.menu.is_none()
                    && matches!(d.wm.active(), Some(App::Launcher | App::Folders)) =>
            {
                if let Some(active) = d.wm.active() {
                    if let Some(app) = d.library.key(active, key) {
                        d.wm.launch(app, bounds);
                    }
                    dirty = Some(bounds);
                }
            }
            Some(Event::Key(key)) if d.menu.is_none() && d.wm.active() == Some(App::Terminal) => {
                let mut line = d.editor.handle(key);
                for _ in 0..31 {
                    if line.is_some() {
                        break;
                    }
                    let Some(next) = input.terminal_key() else {
                        break;
                    };
                    line = d.editor.handle(next);
                }
                if let Some(line) = line {
                    d.term.commit_line(&line);
                    if line.split_whitespace().next() == Some("graphics") {
                        input.mouse.state.x = bounds.w / 2;
                        input.mouse.state.y = bounds.h / 2;
                        graphics::test_scene(c, input, sys);
                        pointer = input.mouse.state;
                        dirty = Some(bounds);
                    } else {
                        commands::run(&mut d.term, &line, sys, frames, input, &d.files.fs)
                    }
                    d.term.prompt();
                }
                if dirty.is_none() {
                    dirty = d.wm.front().map(|w| w.rect)
                }
            }
            Some(Event::Key(_)) | None => {}
        }
        if d.recache {
            theme::wallpaper(c, THEMES[d.theme]);
            d.recache = false;
            dirty = Some(bounds)
        }
        let now = timer::ticks();
        if now - last_tick >= 25 || dirty.is_some() {
            if let Some(r) = d.refresh_tasks() {
                dirty = Some(if dirty.is_some() { bounds } else { r });
            }
        }
        if now - last_tick >= 25 {
            last_tick = now;
            let time = crate::scheduler::time();
            if d.time != time {
                d.time = time;
                if let Some(clock) =
                    d.wm.windows
                        .iter()
                        .find(|w| w.app == App::Clock && !w.hidden)
                {
                    let r = clock.rect;
                    d.paint(
                        c,
                        Rect::new(r.x + r.w / 2 - 110, r.y + r.h / 2 - 18, 220, 40),
                    );
                }
                if dirty.is_none() {
                    dirty = Some(Rect::new(bounds.w - 100, 0, 100, 32))
                } else {
                    d.paint(c, Rect::new(bounds.w - 100, 0, 100, 32))
                }
            }
        }
        if d.dock.animate(bounds, pointer.x, d.hover, now)
            && dirty.is_none_or(|r| r.w != bounds.w || r.h != bounds.h)
        {
            let r = dock::area(bounds);
            d.paint(c, Rect::new(0, r.y - 82, bounds.w, r.h + 94));
            cursor::draw(c, pointer);
        }
        if let Some(r) = dirty {
            d.paint(c, r);
            if moved && d.wm.active() == Some(App::Terminal) && pointer.buttons & 1 != 0 {
                ready = true
            }
        }
        if moved || dirty.is_some() {
            cursor::draw(c, pointer);
            if moved {
                let _ = writeln!(
                    serial::Log,
                    "DESK {} {} {}",
                    pointer.x,
                    pointer.y,
                    pointer.buttons
                );
            }
            if ready {
                serial::send("TERMINAL READY\n")
            }
        } else {
            // The PIT wakes the CPU every 10 ms. Do not sleep in the middle
            // of a queued PS/2 packet or while a button is being dragged.
            if pointer.buttons == 0 && crate::system::input(0x64) & 1 == 0 {
                // IRQ0 is enabled by timer::start and the boot CPU owns input.
                unsafe { core::arch::asm!("hlt", options(nomem, nostack)) }
            } else {
                core::hint::spin_loop()
            }
        }
    }
}
