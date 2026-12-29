use super::{
    dock::Dock,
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
    pub(super) interaction: super::interaction::Interaction,
    pub(super) prefs: super::preferences::Prefs,
    motion: Option<(Rect, u64, bool)>,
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
        let t = self.palette();
        c.clipped(dirty, |c| {
            c.restore(dirty);
            for (i, app) in [App::Folders, App::Launcher].into_iter().enumerate() {
                let r = self.app_rect(i);
                let x = r.x + r.w / 2;
                let side = self.files.side;
                icon(c, app, Rect::new(x - side / 2, r.y, side, side));
                let face = graphics::font::Face::Small;
                center(c, x + 1, r.y + side + 6, app.title(), 0x131b2c, face);
                center(c, x, r.y + side + 5, app.title(), t.ink, face);
            }
            self.files.icons(c);
            self.draw_selection(c);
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
            if let Some((r, start, opening)) = self.motion {
                let elapsed = timer::ticks().saturating_sub(start).min(14) as i32;
                let gap = if opening { 0 } else { elapsed * elapsed / 8 };
                let a = Rect::new(r.x + gap, r.y + gap, r.w - 2 * gap, r.h - 2 * gap);
                c.round(
                    a,
                    12,
                    t.glass,
                    ((14 - elapsed) * if opening { 7 } else { 12 }) as u8,
                );
            }
            if let Some(search) = &self.search {
                search.draw(c);
            }
            if !self.wm.fullscreen() && dirty.bottom() >= self.dock.area(self.bounds).y - 90 {
                self.dock.draw(c, &self.wm, t, self.hover);
            }
            if !self.wm.fullscreen() {
                menu_bar::draw(c, &self.wm, t, self.menu, self.time, self.free);
            }
            if self.menu == Some(Menu::Controls) {
                self.controls(c, t)
            }
            self.overlay(c, t);
        });
        c.present(dirty);
    }
    fn pointer(&mut self, p: Pointer, last: Pointer) -> Option<Rect> {
        if let Some(dirty) = self.interact(p, last) {
            return dirty;
        }
        self.hover = self
            .dock
            .hit(self.bounds, p.x, p.y)
            .filter(|_| !self.wm.fullscreen());
        if let Some(launch) = self.dock.gesture(self.bounds, p) {
            self.hover = self
                .dock
                .hit(self.bounds, p.x, p.y)
                .filter(|_| !self.wm.fullscreen());
            if let Some(app) = launch {
                self.wm.launch(app, self.bounds);
                return Some(self.bounds);
            }
            let tray = self.dock.area(self.bounds);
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
    let physical = c.bounds;
    let mut bounds = physical;
    term.windowed();
    let mut d = Desktop {
        bounds,
        wm: Manager::default(),
        interaction: Default::default(),
        prefs: Default::default(),
        motion: None,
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
    let mut last_app = 0;
    let mut frames_drawn = 0u64;
    let mut painted = 0u64;
    let mut render_ticks = 0u64;
    loop {
        sys.service();
        let mut dirty = None;
        let mut moved = false;
        let mut ready = false;
        let editing = d.menu.is_none()
            && d.search.is_none()
            && matches!(d.wm.active(), Some(App::Text | App::Files));
        input.text_layout(editing && d.files.tr);
        input.mouse.speed = d.prefs.speed;
        let before = d.wm.windows.len();
        let previous = d.wm.front().map(|w| w.rect);
        let event = input.poll();
        d.interaction.ctrl = input.keyboard.ctrl;
        d.interaction.shift = input.keyboard.shift != 0;
        d.files.doc.shift = d.interaction.shift;
        match event {
            Some(Event::Pointer(p)) => {
                cursor::erase(c, pointer);
                dirty = d.pointer(p, pointer);
                pointer = p;
                moved = true;
            }
            Some(Event::Key(key)) if d.shortcut_key(key) => dirty = Some(bounds),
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
                    d.search_open(app);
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
        let next = if d.prefs.large {
            Rect::new(0, 0, physical.w * 5 / 6, physical.h * 5 / 6)
        } else {
            physical
        };
        if next.w < 800 || next.h < 570 {
            if d.prefs.large {
                d.prefs.large = false;
                d.notify("120% için en az 960 x 684 gerekir.".into());
            }
        } else if bounds.w != next.w {
            bounds = next;
            d.bounds = next;
            c.viewport(next);
            input.mouse.viewport(next.w, next.h);
            pointer = input.mouse.state;
            d.wm.reflow(next);
            d.prefs.app_positions = [None; 2];
            d.recache = true;
            d.motion = None;
        }
        if d.recache {
            d.wallpaper(c);
            d.recache = false;
            dirty = Some(bounds)
        }
        let now = timer::ticks();
        let hidden = d.dock.auto
            && pointer.y < bounds.h - 4
            && (d.dock.hidden || pointer.y < d.dock.area(bounds).y - 24);
        if hidden != d.dock.hidden {
            d.dock.hidden = hidden;
            dirty = Some(bounds);
        }
        c.blur = d.prefs.blur;
        c.opacity = d.prefs.opacity;
        if d.wm.windows.len() != before && !d.dock.still {
            let opening = d.wm.windows.len() > before;
            let r = if opening {
                d.wm.front().map(|w| w.rect)
            } else {
                previous
            };
            d.motion = r.map(|r| (r, now, opening));
        }
        if let Some((r, start, _)) = d.motion {
            if now.saturating_sub(start) >= 14 {
                d.motion = None;
            }
            if dirty.is_none() {
                dirty = Some(r);
            }
        }
        if d.expire(now) {
            dirty = Some(bounds);
        }
        if now - last_tick >= 25 || dirty.is_some() {
            if let Some(r) = d.refresh_tasks() {
                dirty = Some(if dirty.is_some() { bounds } else { r });
            }
        }
        if now - last_tick >= 25 {
            last_tick = now;
            if let Some(s) = crate::process::snapshot()
                .iter()
                .filter(|s| {
                    s.pid > last_app && s.user() && !s.stoppable() && s.name().ends_with(".biz")
                })
                .max_by_key(|s| s.pid)
            {
                last_app = s.pid;
                let outcome = if s.fault == 0 {
                    alloc::format!("{}   Sonuç: {}", s.name(), s.result)
                } else {
                    alloc::format!("{}   Hata #{}", s.name(), s.fault)
                };
                d.notify(outcome);
                dirty = Some(bounds);
            }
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
            let r = d.dock.area(bounds);
            d.paint(c, Rect::new(0, r.y - 82, bounds.w, r.h + 94));
            cursor::draw(c, pointer);
        }
        if let Some(r) = dirty {
            let start = timer::ticks();
            d.paint(c, r);
            let region = bounds.intersect(r);
            painted += region.w as u64 * region.h as u64;
            frames_drawn += 1;
            render_ticks += timer::ticks().saturating_sub(start);
            if frames_drawn.is_multiple_of(32) {
                let _ = writeln!(
                    serial::Log,
                    "RENDER batches={frames_drawn} pixels={painted} ticks={render_ticks}"
                );
            }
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
