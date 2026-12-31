use super::{
    dock::Dock,
    menu_bar::{self, Menu},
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
};
use core::fmt::Write;

pub(super) struct Desktop<'a> {
    pub(super) space: super::workspace::Workspace,
    pub(super) parked: Option<alloc::boxed::Box<super::profiles::Profile>>,
    pub(super) session: super::session::Session,
    pub(super) interaction: super::interaction::Interaction,
    pub(super) prefs: super::preferences::Prefs,
    pub(super) motion: super::animation::Animator,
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
    pub(super) ps2: bool,
    pub(super) mouse: bool,
    pub(super) dock: Dock,
    pub(super) hover: Option<App>,
    pub(super) lights: Option<Rect>,
    pub(super) time: Option<(u8, u8, u8)>,
}
impl Desktop<'_> {
    fn paint(&self, c: &mut Canvas<'_>, dirty: Rect) {
        let t = self.palette();
        c.clipped(dirty, |c| {
            // Only opaque content can hide lower layers. Exclude translucent
            // titles, corners, shadows and borders from the occlusion test.
            let covered = self.wm.windows.iter().rposition(|w| {
                let r = w.rect;
                !w.hidden
                    && Rect::new(r.x + 14, r.y + 32, r.w - 28, r.h - 46).intersect(dirty) == dirty
            });
            if covered.is_none() {
                c.restore(dirty);
                if self.space.widgets {
                    self.widgets(c);
                }
                for (i, app) in [App::Folders, App::Launcher].into_iter().enumerate() {
                    let r = self.app_rect(i);
                    self.files.desktop_item(
                        c,
                        r,
                        app.title(),
                        self.interaction.apps.contains(&app),
                        |c, tile| crate::ui::icon::icon(c, app, tile),
                    );
                }
                self.files.icons(c);
                self.draw_selection(c);
            }
            let mut used = 0;
            let layers = &self.wm.windows[covered.unwrap_or(0)..];
            for (index, w) in layers.iter().enumerate() {
                let damage = w.rect.pad(22).intersect(dirty);
                if layers[index + 1..].iter().any(|upper| {
                    let r = upper.rect;
                    !upper.hidden
                        && Rect::new(r.x + 14, r.y + 33, r.w - 28, r.h - 47).intersect(damage)
                            == damage
                }) {
                    continue;
                }
                if !w.hidden
                    && w.rect.x - 16 < dirty.right()
                    && w.rect.right() + 16 > dirty.x
                    && w.rect.y - 16 < dirty.bottom()
                    && w.rect.bottom() + 22 > dirty.y
                {
                    if !w.is_full() {
                        let r = w.rect;
                        c.lens(Rect::new(r.x + 1, r.y + 1, r.w - 2, 31), 11, t.glass, |_| 0);
                    }
                    if let Some(src) = self.motion.drag.filter(|src| {
                        src.w == w.rect.w - 28
                            && src.h == w.rect.h - 47
                            && self.wm.front().is_some_and(|front| core::ptr::eq(w, front))
                    }) {
                        // Reuse the captured opaque client area, but blend the
                        // translucent title and shadow against the new location.
                        let r = w.rect;
                        let inner = Rect::new(r.x + 14, r.y + 33, r.w - 28, r.h - 47);
                        for strip in [
                            Rect::new(r.x - 22, r.y - 22, r.w + 44, 55),
                            Rect::new(r.x - 22, inner.bottom(), r.w + 44, 36),
                            Rect::new(r.x - 22, inner.y, 36, inner.h),
                            Rect::new(inner.right(), inner.y, 36, inner.h),
                        ] {
                            c.clipped(strip, |c| self.window(c, w, t));
                        }
                        c.composite(src, inner, 255);
                    } else {
                        c.client(w.rect, &mut used, |c| self.window(c, w, t));
                    }
                }
            }
            if let Some(search) = &self.search {
                search.draw(c, t);
            }
            if !self.wm.fullscreen() && dirty.bottom() >= self.dock.area(self.bounds).y - 254 {
                self.dock.draw(c, &self.wm, t, self.hover);
                if let Some(app) = self.hover.filter(|_| !self.dock.hidden) {
                    if let Some(w) = self
                        .wm
                        .windows
                        .iter()
                        .rev()
                        .find(|w| w.hidden && w.app == app)
                    {
                        let slot = self.dock.destination(self.bounds, app);
                        let a = Rect::new(
                            (slot.x + slot.w / 2 - 94).clamp(4, self.bounds.w - 192),
                            self.dock.area(self.bounds).y - 250,
                            188,
                            106,
                        );
                        c.round(a, 12, t.glass, 242);
                        c.thumbnail(w.rect, a.pad(-6), t.glass, |c| self.window(c, w, t));
                    }
                }
            }
            if !self.wm.fullscreen() {
                menu_bar::draw(c, &self.wm, t, self.menu, self.time);
            }
            if self.menu == Some(Menu::Controls) {
                self.controls(c, t)
            }
            self.overlay(c, t);
            self.draw_space(c);
            c.cache_scene(if self.session.panel {
                None
            } else {
                self.motion.area()
            });
            self.motion.paint(c);
            if self.session.panel {
                self.session.draw_panel(c, t);
            }
        });
        c.present(dirty);
    }
    fn pointer(&mut self, p: Pointer, last: Pointer, sys: &mut System) -> Option<Rect> {
        if p.buttons & 1 == 0 || self.wm.active() != Some(App::Tool(8)) {
            self.space.tools.paint.release();
        } else if last.buttons & 1 != 0 && self.space.tools.paint.drawing() {
            let r = self.wm.front()?.rect;
            return self.space.tools.paint.drag(r, p.x, p.y);
        }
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
            return Some(Rect::new(0, tray.y - 254, self.bounds.w, tray.h + 274));
        }
        if p.buttons & 1 != 0 && last.buttons & 1 == 0 {
            self.click(p, sys);
            return Some(self.bounds);
        }
        if p.buttons & 1 == 0 {
            if self.wm.drag.take().is_some() {
                if self.wm.snap(self.bounds, p.x, p.y) {
                    return Some(self.bounds);
                }
                if let Some(w) = self.wm.front() {
                    let _ = writeln!(serial::Log, "DROPPED {} {}", w.rect.x, w.rect.y);
                    return Some(w.rect.pad(22));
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
    let initial_scale = if physical.w >= 3840 && physical.h >= 2160 {
        200
    } else if physical.w >= 2560 && physical.h >= 1440 {
        150
    } else {
        100
    };
    let mut bounds = Rect::new(
        0,
        0,
        physical.w * 100 / initial_scale,
        physical.h * 100 / initial_scale,
    );
    c.viewport(bounds);
    input.mouse.viewport(bounds.w, bounds.h);
    input.mouse.state.x = bounds.w / 2;
    input.mouse.state.y = bounds.h / 2;
    term.windowed();
    let mut d = Desktop {
        space: Default::default(),
        parked: None,
        session: Default::default(),
        bounds,
        wm: Manager::default(),
        interaction: Default::default(),
        prefs: Default::default(),
        motion: Default::default(),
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
        ps2: input.ps2,
        mouse: input.mouse.id.is_some(),
        dock: Dock::default(),
        hover: None,
        lights: None,
        time: crate::scheduler::time(),
    };
    d.prefs.scale = initial_scale;
    let _ = writeln!(
        serial::Log,
        "VIEWPORT {}x{} scale={initial_scale}",
        bounds.w,
        bounds.h
    );
    let mut pointer = input.mouse.state;
    let mut saved = crate::storage::Layout::default();
    let mut volume = crate::devices::Device::Volume
        .attach(|| crate::storage::Volume::open(frames, &mut d.files.fs, &mut saved));
    d.import(saved.prefs);
    d.files.positions = saved.positions;
    d.prefs.wall = saved.wall;
    for (i, p) in saved.apps.into_iter().enumerate() {
        if p.is_some() {
            d.prefs.app_positions[i] = Some(d.files.cell_at(bounds, i, p));
        }
    }
    d.dock.full_bin = !d.files.fs.discarded().is_empty();
    if !input.ps2 {
        d.wm.launch(App::Terminal, bounds);
        let _=writeln!(d.term,"PS/2 bulunamadı. Hyper-V Gen 2 klavyesi desteklenmiyor.\nCOM1 bağlıysa 115200 8N1 ile yazın. Ctrl+T terminali açar.");
        d.term.prompt();
    }
    #[cfg(feature = "net-tests")]
    if let Some(page) = sys.page.take() {
        use crate::vfs::{Vfs, ROOT};
        if let Ok(file) = d.files.fs.create(ROOT, "lab.html", false) {
            if let Ok(handle) = d.files.fs.open(file, true) {
                let _ = d.files.fs.write(handle, page.as_bytes());
            }
        }
    }
    d.wallpaper(c);
    d.paint(c, bounds);
    cursor::draw(c, pointer);
    let mut gpu =
        crate::devices::Device::Gpu.attach(|| graphics::virtio_gpu::Gpu::attach(frames, c));
    if let Some(device) = &mut gpu {
        if device.present(c, Some(bounds), pointer) {
            serial::send("VIRTIO GPU SCANOUT OK\n");
        } else {
            gpu = None;
        }
    }
    d.free = frames.usable - frames.used;
    d.session.push("Bız OS   /   Masaüstü hazır");
    crate::devices::report(&mut serial::Log);
    serial::send("DESKTOP READY\n");
    let mut last_tick = timer::ticks();
    let mut last_app = 0;
    let epoch = last_tick;
    let mut frames_drawn = 0u64;
    let mut costs = [0u64; 128];
    let mut measured = 0usize;
    let mut reused = 0u64;
    let mut sample = (timer::ticks(), 0u64, 0u64);
    let mut painted = 0u64;
    let mut period = 1u64;
    let mut worst = 0u64;
    let mut render_ticks = 0u64;
    loop {
        sys.service();
        let mut dirty = None;
        let mut moved = false;
        let mut ready = false;
        let mut text_update = None;
        let editing = d.menu.is_none()
            && d.search.is_none()
            && matches!(
                d.wm.active(),
                Some(App::Text | App::Files | App::Tool(2 | 5))
            );
        input.text_layout(
            (if d.space.open() {
                matches!(d.space.view, super::workspace::View::Grid)
            } else {
                editing
            }) && d.files.tr,
        );
        input.mouse.speed = d.prefs.speed;
        let before = d.scene();
        let previous_view = d.space.view;
        let previous_area = d.space.area_number();
        let was_pressed = pointer.buttons != 0;
        let dragging = d.wm.drag.is_some();
        let resizing = d.resizing();
        let current = bounds;
        let event = input.desktop_event();
        d.interaction.ctrl = input.keyboard.ctrl;
        d.interaction.shift = input.keyboard.shift != 0;
        d.files.doc.shift = d.interaction.shift;
        d.files.doc.ctrl = d.interaction.ctrl;
        match event {
            Some(Event::Key(crate::keyboard::Key::Lock)) => {
                d.motion = Default::default();
                d.lock(c, input, sys, &mut gpu);
                pointer = input.mouse.state;
                dirty = Some(bounds);
            }
            Some(Event::Key(key)) if !d.session.panel && d.workspace_key(key) => {
                d.motion = Default::default();
                dirty = Some(bounds);
            }
            Some(Event::Pointer(p)) if d.space.open() => {
                cursor::erase(c, pointer);
                dirty = d.workspace_pointer(p, pointer);
                pointer = p;
                moved = true;
            }
            Some(Event::Key(crate::keyboard::Key::Notices)) => {
                d.menu = None;
                d.search = None;
                d.session.toggle();
                dirty = Some(bounds);
            }
            Some(Event::Key(key)) if d.session.panel => {
                if matches!(key, crate::keyboard::Key::Escape) {
                    d.session.toggle();
                    dirty = Some(bounds);
                }
            }
            Some(Event::Pointer(p)) if d.session.panel => {
                cursor::erase(c, pointer);
                if p.buttons & 1 != 0 && pointer.buttons & 1 == 0 {
                    d.session.panel_click(bounds, p.x, p.y);
                    dirty = Some(bounds);
                }
                pointer = p;
                moved = true;
            }
            Some(Event::Pointer(p)) => {
                cursor::erase(c, pointer);
                let previous = d.lights;
                dirty = d.pointer(p, pointer, sys);
                d.lights =
                    d.wm.front()
                        .map(|w| Rect::new(w.rect.x + 6, w.rect.y + 6, 60, 20))
                        .filter(|a| a.contains(p.x, p.y) && p.buttons == 0 && d.menu.is_none());
                if d.lights != previous {
                    for badge in [previous, d.lights].into_iter().flatten() {
                        dirty = Some(dirty.map_or(badge, |r| r.union(badge)));
                    }
                }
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
                text_update = Some(if d.files.tr { "TR" } else { "US" });
                dirty = Some(bounds);
            }
            Some(Event::Key(crate::keyboard::Key::Escape)) => {
                d.prefs.query.clear();
                if d.wm.active() == Some(App::Photos) {
                    if let Some(gallery) = d.wm.gallery_mut() {
                        gallery.back();
                    }
                }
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
                    if active == App::Text {
                        use crate::keyboard::Key;
                        text_update = match key {
                            Key::SelectAll => Some("SELECT"),
                            Key::Cut => Some("CUT"),
                            Key::Paste => Some("PASTE"),
                            Key::Text(_) => Some("EDIT"),
                            _ => None,
                        };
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
            Some(Event::Key(crate::keyboard::Key::Text(' ')))
                if d.menu.is_none() && d.wm.active() == Some(App::Photos) =>
            {
                if let Some(v) = &mut d.files.video {
                    v.toggle();
                    serial::send("VIDEO TOGGLE\n");
                }
            }
            Some(Event::Key(key))
                if d.menu.is_none() && matches!(d.wm.active(), Some(App::Tool(_))) =>
            {
                if let Some(App::Tool(n)) = d.wm.active() {
                    d.tool_key(n, key);
                    dirty = if matches!(key, crate::keyboard::Key::Save)
                        || (matches!(n, 6 | 8) && matches!(key, crate::keyboard::Key::Enter))
                    {
                        Some(bounds)
                    } else {
                        d.wm.front().map(|w| w.rect)
                    };
                }
            }
            Some(Event::Key(key)) if d.menu.is_none() && d.wm.active() == Some(App::Settings) => {
                match key {
                    crate::keyboard::Key::Text(ch) if d.prefs.query.len() < 28 => {
                        d.prefs.query.push(ch)
                    }
                    crate::keyboard::Key::Backspace => {
                        d.prefs.query.pop();
                    }
                    _ => {}
                }
                dirty = d.wm.front().map(|w| w.rect);
            }
            Some(Event::Key(key)) if d.menu.is_none() && d.wm.active() == Some(App::Web) => {
                d.files.web.key(&d.files.fs, key);
                dirty = d.wm.front().map(|w| w.rect);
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
                    let command = line.trim();
                    if !d.session.owner()
                        && matches!(
                            command.split_whitespace().next(),
                            Some(
                                "kill"
                                    | "priority"
                                    | "shutdown"
                                    | "reboot"
                                    | "panic"
                                    | "sync"
                                    | "run"
                                    | "ps"
                                    | "tasks"
                                    | "install"
                                    | "uninstall"
                            )
                        )
                    {
                        let _ = writeln!(d.term, "Permission denied");
                    } else if command == "sync" {
                        let msg = match &mut volume {
                            Some(v) if d.session.owner() => {
                                if v.save(&d.files.fs, d.layout()) {
                                    "Snapshot committed"
                                } else {
                                    "Snapshot failed"
                                }
                            }
                            Some(_) => "Permission denied",
                            None => "RAM only: no designated volume",
                        };
                        let _ = writeln!(d.term, "{msg}");
                    } else if matches!(
                        command.split_whitespace().next(),
                        Some("reboot" | "shutdown")
                    ) && d.session.owner()
                        && volume
                            .as_mut()
                            .is_some_and(|v| !v.save(&d.files.fs, d.layout()))
                    {
                        let _ = writeln!(d.term, "Snapshot failed; power action cancelled");
                    } else if let Some(name) = command.strip_prefix("profile ") {
                        if d.switch_profile(name, c, input, sys, &mut gpu) {
                            pointer = input.mouse.state;
                            dirty = Some(bounds);
                        }
                    } else if let Some(path) = command.strip_prefix("video ") {
                        if path == "stop" {
                            d.files.video = None;
                            dirty = Some(bounds);
                        } else if path.ends_with(".y4m")
                            && crate::tools::lookup(&d.files.fs, path)
                                .and_then(|id| d.files.open(id))
                                == Some(App::Photos)
                        {
                            d.wm.launch(App::Photos, bounds);
                            dirty = Some(bounds);
                        } else {
                            let _ = writeln!(d.term, "Cannot open Y4M");
                        }
                    } else if command == "web" {
                        d.files.web.visit(&d.files.fs, "");
                        d.wm.launch(App::Web, bounds);
                        dirty = Some(bounds);
                    } else if let Some(path) = command.strip_prefix("web ") {
                        d.files.web.visit(&d.files.fs, path);
                        d.wm.launch(App::Web, bounds);
                        dirty = Some(bounds);
                    } else if command == "whoami" {
                        let _ = writeln!(d.term, "Profile {}", d.session.name());
                    } else if command == "graphics" {
                        input.mouse.state.x = bounds.w / 2;
                        input.mouse.state.y = bounds.h / 2;
                        graphics::test_scene(c, input, sys);
                        pointer = input.mouse.state;
                        dirty = Some(bounds);
                    } else {
                        commands::run(&mut d.term, &line, sys, frames, input, &mut d.files.fs);
                        if matches!(
                            command.split_whitespace().next(),
                            Some(
                                "mkdir"
                                    | "write"
                                    | "install"
                                    | "uninstall"
                                    | "trash"
                                    | "restore"
                                    | "copy"
                                    | "move"
                            )
                        ) {
                            dirty = Some(bounds);
                        }
                    }
                    d.term.prompt();
                }
                if dirty.is_none() {
                    dirty = d.wm.front().map(|w| w.rect)
                }
            }
            Some(Event::Key(_)) | None => {}
        }
        if dirty.is_some() && d.dock.sync_tools(&d.wm) {
            d.hover = None;
            dirty = Some(bounds);
        }
        let scale = d.prefs.scale;
        let next = Rect::new(0, 0, physical.w * 100 / scale, physical.h * 100 / scale);
        if next.w < 800 || next.h < 570 {
            if scale != 100 {
                d.prefs.scale = 100;
                d.notify("Seçilen ölçek ekrana sığmıyor.".into());
            }
        } else if bounds != next {
            input.mouse.state.x = input.mouse.state.x * next.w / bounds.w;
            input.mouse.state.y = input.mouse.state.y * next.h / bounds.h;
            bounds = next;
            d.bounds = next;
            c.viewport(next);
            input.mouse.viewport(next.w, next.h);
            pointer = input.mouse.state;
            d.wm.reflow(next);
            d.wm.drag = None;
            for r in d.prefs.app_positions.iter_mut().flatten() {
                r.x = (r.x * next.w / current.w).clamp(0, next.w - r.w);
                r.y = (r.y * next.h / current.h).clamp(30, next.h - r.h - 76);
            }
            for (_, x, y) in &mut d.files.positions {
                *x = *x * next.w / current.w;
                *y = *y * next.h / current.h;
            }
            d.recache = true;
            d.motion = Default::default();
        }
        if d.space.dynamic {
            if let Some((hour, _, _)) = d.time {
                let night = !(7..19).contains(&((hour + 3) % 24));
                if d.prefs.dawn != night {
                    d.prefs.dawn = night;
                    d.recache = true;
                }
            }
        }
        if d.recache {
            d.wallpaper(c);
            d.recache = false;
            dirty = Some(bounds)
        }
        if let Some(id) = d.files.photo.take() {
            if let Some(gallery) = d.wm.gallery_mut() {
                gallery.focus(&d.files.fs, id);
            }
        }
        let now = timer::ticks();
        if now.saturating_sub(sample.0) >= 100 {
            d.space.fps = ((frames_drawn - sample.1) * 100 / (now - sample.0)) as usize;
            d.space.mean_ms = ((render_ticks - sample.2) * 10)
                .checked_div(frames_drawn - sample.1)
                .unwrap_or(0);
            sample = (now, frames_drawn, render_ticks);
            if d.space.widgets && !d.wm.fullscreen() {
                let tile = Rect::new(0, 30, 210, 206);
                dirty = Some(dirty.map_or(tile, |r| r.union(tile)));
            }
        }
        let hidden = d.dock.auto
            && pointer.y < bounds.h - 4
            && (d.dock.hidden || pointer.y < d.dock.area(bounds).y - 24);
        if hidden != d.dock.hidden {
            d.dock.hidden = hidden;
            dirty = Some(bounds);
        }
        {
            use crate::vfs::Vfs;
            if dirty.is_some() {
                d.dock.full_bin = d.files.fs.list(crate::vfs::BIN).next().is_some();
            }
        }
        c.lcd = d.prefs.lcd;
        c.blur = if d.wm.drag.is_some() {
            d.prefs.blur.min(3)
        } else {
            d.prefs.blur
        };
        c.opacity = d.prefs.opacity;
        if d.files.advance_scroll(now) {
            if let Some(w) =
                d.wm.windows
                    .iter()
                    .find(|w| w.app == App::Files && !w.hidden)
            {
                dirty = Some(dirty.map_or(w.rect, |r| r.union(w.rect)));
            }
        }
        if d.expire(now) {
            dirty = Some(bounds);
        }
        if d.wm
            .windows
            .iter()
            .any(|w| w.app == App::Photos && !w.hidden)
            && d.files.video.as_mut().is_some_and(|v| v.advance(now))
        {
            for w in
                d.wm.windows
                    .iter()
                    .filter(|w| w.app == App::Photos && !w.hidden)
            {
                dirty = Some(dirty.map_or(w.rect, |a| a.union(w.rect)));
            }
        }
        let mut extra_clock = None;
        if now - last_tick >= 25 {
            if let Some(r) = d.refresh_tasks() {
                dirty = Some(dirty.map_or(r, |a| a.union(r)));
            }
            last_tick = now;
            if let Some(s) = crate::process::snapshot()
                .iter()
                .filter(|s| {
                    d.session.owner()
                        && s.pid > last_app
                        && s.user()
                        && !s.stoppable()
                        && s.name().ends_with(".biz")
                })
                .max_by_key(|s| s.pid)
            {
                last_app = s.pid;
                let _ = writeln!(
                    serial::Log,
                    "APP RESULT {} {} fault={}",
                    s.name(),
                    s.result,
                    s.fault
                );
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
                for clock in
                    d.wm.windows
                        .iter()
                        .filter(|w| w.app == App::Clock && !w.hidden)
                {
                    let r = clock.rect;
                    let face = Rect::new(r.x + r.w / 2 - 110, r.y + r.h / 2 - 64, 220, 154);
                    dirty = Some(dirty.map_or(face, |region| region.union(face)));
                }
                if !d.wm.fullscreen() {
                    let clock = Rect::new(bounds.w - 265, 0, 265, 32);
                    if gpu.is_none() && dirty.is_some_and(|r| r.y >= clock.bottom()) {
                        extra_clock = Some(clock);
                    } else {
                        dirty = Some(dirty.map_or(clock, |r| r.union(clock)));
                    }
                }
            }
        }

        if d.space.view == super::workspace::View::Overview && dirty.is_some() {
            dirty = Some(bounds);
            extra_clock = None;
        }
        let mut fade_only = false;
        if previous_area != d.space.area_number()
            || previous_view != d.space.view
            || d.space.open()
            || d.dock.still
            || current != bounds
            || resizing
            || d.resizing()
            || dragging
            || d.wm.drag.is_some()
        {
            if !dragging || d.wm.drag.is_none() {
                d.motion = Default::default();
            }
        } else {
            let after = d.scene();
            if before != after
                && (pointer.buttons == 0
                    || before.popup != after.popup
                    || before.front != after.front
                    || before.theme != after.theme)
            {
                let slot = before.front.map(|(a, _)| d.dock.destination(bounds, a));
                d.motion.change(c, before, after, now, slot);
                dirty = Some(bounds);
            }
            if let Some(area) = d.motion.advance(now, period) {
                fade_only = dirty.is_none() && !d.session.panel;
                dirty = Some(dirty.map_or(area, |r| r.union(area)));
            }
        }
        let mut extra_tray = None;
        let prior = d.dock.damage(bounds);
        if !d.space.open()
            && d.dock.animate(bounds, pointer.x, d.hover, now, period)
            && !d.wm.fullscreen()
            && dirty.is_none_or(|r| r.w != bounds.w || r.h != bounds.h)
        {
            fade_only = false;
            let tray = prior.union(d.dock.damage(bounds));
            // A small window and dock can be far apart at native 1080p.
            // Keep non-overlapping damage separate on the direct VGA path.
            if gpu.is_none() && dirty.is_some_and(|region| region.bottom() <= tray.y) {
                extra_tray = Some(tray);
            } else {
                dirty = Some(dirty.map_or(tray, |region| region.union(tray)));
            }
        }
        if core::mem::take(&mut d.space.tools.extra.capture) {
            d.space.tools.status[7] = super::utilities::capture(c, &mut d.files.fs);
            dirty = Some(bounds);
        }
        if let Some(r) = dirty {
            let start = timer::ticks();
            let stamp = sys.clock.stamp();
            if fade_only && c.restore_scene(r) {
                d.motion.paint(c);
                c.present(r);
                reused += 1;
            } else {
                d.paint(c, r);
            }
            if let Some(clock) = extra_clock {
                d.paint(c, clock);
                painted += (clock.w * clock.h) as u64;
            }
            if let Some(tray) = extra_tray {
                d.paint(c, tray);
                let clipped = bounds.intersect(tray);
                painted += clipped.w as u64 * clipped.h as u64;
            }
            if !dragging && d.wm.drag.is_some() {
                if let Some(w) = d.wm.front() {
                    let a = w.rect;
                    let inner = Rect::new(a.x + 14, a.y + 33, a.w - 28, a.h - 47);
                    c.snapshot(inner);
                    d.motion.drag = Some(inner);
                }
            }
            let region = bounds.intersect(r);
            painted += region.w as u64 * region.h as u64;
            frames_drawn += 1;
            let cost = timer::ticks().saturating_sub(start);
            render_ticks += cost;
            // Reject long stalls that could alias across the 24-bit counter wrap.
            if let Some(us) = sys.clock.render_us(stamp).filter(|_| cost < 460) {
                costs[measured % 128] = us;
                measured += 1;
            }
            d.motion.record(cost);
            worst = worst.max(cost);
            period = if cost >= 5 {
                5
            } else if cost >= 3 {
                3
            } else {
                period.saturating_sub(1).max(1)
            };
            if frames_drawn.is_multiple_of(32) {
                if measured > 0 {
                    let mut sorted = costs;
                    let sample = &mut sorted[..measured.min(128)];
                    sample.sort_unstable();
                    let n = sample.len();
                    let _ = writeln!(
                        serial::Log,
                        "PROFILE n={n} min_us={} avg_us={} p99_us={} max_us={} fps={}",
                        sample[0],
                        sample.iter().sum::<u64>() / n as u64,
                        sample[(99 * n).div_ceil(100) - 1],
                        sample[n - 1],
                        d.space.fps
                    );
                }
                let _ = writeln!(
                    serial::Log,
                    "RENDER batches={frames_drawn} pixels={painted} ticks={render_ticks} elapsed={} heap={} pool={} min_ticks={period} peak_ticks={worst} reused={reused}",
                    timer::ticks().saturating_sub(epoch),crate::heap::used(),frames.used
                );
            }
            if moved && d.wm.active() == Some(App::Terminal) && pointer.buttons & 1 != 0 {
                ready = true
            }
        }
        if moved || dirty.is_some() {
            cursor::draw(c, pointer);
            if let Some(device) = &mut gpu {
                if !device.present(c, dirty, pointer) {
                    serial::send("GPU MIRROR STOPPED\n");
                    gpu = None;
                }
            }
            if moved {
                let _ = writeln!(
                    serial::Log,
                    "DESK {} {} {}",
                    pointer.x,
                    pointer.y,
                    pointer.buttons
                );
            }
            if d.wm.windows.is_empty() && moved && was_pressed && pointer.buttons == 0 {
                let _ = writeln!(
                    serial::Log,
                    "COMPOSITOR IDLE {} {}",
                    crate::heap::used(),
                    frames.used
                );
            }
            // Signal completion after painting, without printing document contents.
            if let Some(action) = text_update {
                let _ = writeln!(
                    serial::Log,
                    "TEXT FRAME {action} {}",
                    d.files.doc.body.len()
                );
            }
            if ready {
                serial::send("TERMINAL READY\n")
            }
        } else {
            // Sleep between PS/2 packets even when a button is held.
            if input.idle() && (input.ps2 || crate::timer::ticks() > 0) {
                // IRQ0 is enabled by timer::start and the boot CPU owns input.
                unsafe { core::arch::asm!("hlt", options(nomem, nostack)) }
            } else {
                core::hint::spin_loop()
            }
        }
    }
}
