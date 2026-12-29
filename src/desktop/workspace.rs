use super::{
    golden,
    tools::Tools,
    window_manager::{App, Manager, APPS},
    Desktop,
};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    keyboard::Key,
    serial,
    ui::{icon::icon, label::center},
    vfs::{Id, Vfs},
};
use alloc::{format, string::String};
#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum View {
    #[default]
    Desk,
    Grid,
    Overview,
    Preview(Id),
    Tool(usize),
}
#[derive(Default)]
pub(super) struct Workspace {
    pub view: View,
    other: Manager,
    second: bool,
    pub widgets: bool,
    pub dynamic: bool,
    pub fps: usize,
    pub mean_ms: u64,
    pub tools: Tools,
    query: String,
    cursor: usize,
    origin: Option<(i32, i32)>,
    drag: Option<(i32, i32)>,
}
impl Workspace {
    pub fn frame(&self, b: Rect) -> Rect {
        let mut a = panel(b);
        if let Some((x, y)) = self.origin {
            a.x = x.clamp(0, b.w - a.w);
            a.y = y.clamp(0, b.h - a.h);
        }
        a
    }
    pub fn area_number(&self) -> usize {
        1 + usize::from(self.second)
    }
    pub fn open(&self) -> bool {
        self.view != View::Desk
    }
    fn matches(&self, i: usize) -> bool {
        self.query.is_empty() || title(i).to_lowercase().contains(&self.query.to_lowercase())
    }
    fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        (0..APPS.len() + super::tools::NAMES.len()).filter(|&i| self.matches(i))
    }
}
fn title(i: usize) -> &'static str {
    if let Some(app) = APPS.get(i) {
        app.title()
    } else {
        super::tools::NAMES[i - APPS.len()]
    }
}
fn cell(b: Rect, i: usize) -> Rect {
    let (x, y) = golden::CELLS[i];
    let scale = b.h.min(b.w * 1080 / 1560);
    let size = 108 * scale / 1080;
    Rect::new(
        b.w / 2 + (x - 960) * scale / 1080 - size / 2,
        72 + (y - 72) * scale / 1080 - size / 2,
        size,
        size,
    )
}
fn card(b: Rect, i: usize) -> Rect {
    let w = (b.w - 80) / 4;
    let h = (b.h - 146) / 3;
    Rect::new(
        40 + (i as i32 % 4) * w,
        108 + (i as i32 / 4) * h,
        w - 12,
        h - 12,
    )
}
fn panel(b: Rect) -> Rect {
    let w = (b.w - 44).min(560);
    let h = (b.h - 100).min(448);
    Rect::new((b.w - w) / 2, (b.h - h) / 2, w, h)
}
impl Desktop<'_> {
    pub(super) fn workspace_key(&mut self, key: Key) -> bool {
        if self.space.drag.is_some() && !matches!(key, Key::Escape | Key::Close) {
            return true;
        }
        if self.wm.drag.is_some() || self.resizing() || self.dock.busy() {
            return false;
        }
        let view = self.space.view;
        if let Key::Shell(k) = key {
            self.menu = None;
            self.search = None;
            self.space.drag = None;
            self.space.query.clear();
            self.interaction.dismiss();
            self.space.cursor = 0;
            self.space.view = View::Desk;
            match k {
                0 if view != View::Grid => {
                    self.space.view = View::Grid;
                    serial::send("GRID OPEN\n");
                }
                1 if view != View::Overview => {
                    self.space.view = View::Overview;
                    serial::send("OVERVIEW OPEN\n");
                }
                2 => {
                    core::mem::swap(&mut self.wm, &mut self.space.other);
                    self.space.second = !self.space.second;
                    self.wm.reflow(self.bounds);
                    self.motion = Default::default();
                    self.interaction = Default::default();
                    self.notify(format!("Masaüstü {}", self.space.area_number()));
                    serial::send("SPACE SWITCH\n");
                }
                3 => {
                    self.space.widgets = !self.space.widgets;
                    serial::send("WIDGET TOGGLE\n");
                }
                _ => {}
            }
            return true;
        }
        if view == View::Desk {
            if matches!(key, Key::Text(' '))
                && self.menu.is_none()
                && self.search.is_none()
                && (self.wm.active() == Some(App::Files) && !self.files.pending()
                    || self.wm.active().is_none())
            {
                if let Some(id) = self.selected() {
                    self.space.view = View::Preview(id);
                    serial::send("PREVIEW OPEN\n");
                    return true;
                }
            }
            return false;
        }
        if matches!(key, Key::Escape | Key::Close) {
            self.space.drag = None;
            self.space.view = View::Desk;
            return true;
        }
        if let View::Tool(n) = view {
            self.tool_key(n, key);
            return true;
        }
        if matches!(view, View::Preview(_)) {
            if matches!(key, Key::Text(' ')) {
                self.space.view = View::Desk;
            }
            return true;
        }
        let grid = view == View::Grid;
        let count = if grid {
            self.space.ids().count()
        } else {
            self.wm.windows.len()
        };
        let stride = if grid { 7 } else { 4 };
        let index = self.space.cursor;
        match key {
            Key::Text(ch) if grid && self.space.query.len() < 44 => {
                self.space.query.push(ch);
                self.space.cursor = 0;
            }
            Key::Backspace if grid => {
                self.space.query.pop();
                self.space.cursor = 0;
            }
            Key::Enter if index < count => self.choose(index),
            Key::Left => self.space.cursor = index.saturating_sub(1),
            Key::Up => self.space.cursor = index.saturating_sub(stride),
            Key::Right | Key::Tab => self.space.cursor = (index + 1) % count.max(1),
            Key::Down => self.space.cursor = (index + stride).min(count.saturating_sub(1)),
            _ => {}
        }
        true
    }
    fn choose(&mut self, i: usize) {
        if self.space.view == View::Overview {
            self.wm.focus(i);
            self.space.view = View::Desk;
            return;
        }
        let id = self.space.ids().nth(i);
        if let Some(n) = id {
            if let Some(&a) = APPS.get(n) {
                self.wm.launch(a, self.bounds);
                self.space.view = View::Desk;
            } else {
                self.open_tool(n - APPS.len());
            }
        }
    }
    pub(super) fn workspace_pointer(
        &mut self,
        p: crate::mouse::Pointer,
        last: crate::mouse::Pointer,
        sys: &mut crate::system::System,
    ) -> Option<Rect> {
        let b = self.bounds;
        let old = self.space.frame(b);
        if p.buttons & 1 == 0 {
            self.space.drag = None;
            return None;
        }
        if let Some((dx, dy)) = self.space.drag {
            self.space.origin = Some((p.x - dx, p.y - dy));
            return Some(old.union(self.space.frame(b)).pad(24));
        }
        if last.buttons & 1 != 0 {
            return None;
        }
        let view = self.space.view;
        if matches!(view, View::Tool(_) | View::Preview(_))
            && old.contains(p.x, p.y)
            && p.y < old.y + 36
            && p.x > old.x + 36
        {
            self.space.drag = Some((p.x - old.x, p.y - old.y));
            return None;
        }
        self.workspace_click(p.x, p.y, sys);
        Some(
            if matches!(view, View::Tool(_)) && view == self.space.view {
                old
            } else {
                b
            },
        )
    }
    fn workspace_click(&mut self, x: i32, y: i32, sys: &mut crate::system::System) {
        let b = self.bounds;
        match self.space.view {
            View::Grid | View::Overview => {
                let grid = self.space.view == View::Grid;
                if !grid && y < 92 && (b.w / 2 - 160..b.w / 2 + 160).contains(&x) {
                    if (x >= b.w / 2) != self.space.second {
                        self.workspace_key(Key::Shell(2));
                    } else {
                        self.space.view = View::Desk;
                    }
                    return;
                }
                let count = if grid {
                    self.space.ids().count()
                } else {
                    self.wm.windows.len()
                };
                if let Some(i) = (0..count).find(|&i| {
                    if grid {
                        let rect = cell(b, i).pad(7);
                        Rect::new(rect.x, rect.y, rect.w, rect.h + 16).contains(x, y)
                    } else {
                        card(b, i).contains(x, y)
                    }
                }) {
                    self.choose(i);
                } else {
                    self.space.view = View::Desk;
                }
            }
            View::Tool(n)
                if self.space.frame(b).contains(x, y) && y >= self.space.frame(b).y + 36 =>
            {
                self.tool_click(n, x, y, sys)
            }
            _ => self.space.view = View::Desk,
        }
    }
    pub(super) fn widgets(&self, c: &mut Canvas<'_>) {
        let (size, gap, margin, radius) = golden::WIDGET;
        let r = Rect::new(margin, 44, size, size);
        if c.visible(r).w == 0 || c.visible(r).h == 0 {
            return;
        }
        let t = self.palette();
        c.shadow(r, radius, 10);
        c.lens(r, radius, t.glass, |_| 0);
        c.round(r, radius, t.glass, 180);
        let mid = r.x + r.w / 2;
        let time = self
            .time
            .map(|(h, m, s)| format!("{:02}:{m:02}:{s:02}", (h + 3) % 24))
            .unwrap_or_default();
        for (i, v) in [
            time,
            format!("{} MiB boş", self.free / 1048576),
            format!("{} FPS / {} ms", self.space.fps, self.space.mean_ms),
            format!("Alan {}", self.space.area_number()),
        ]
        .iter()
        .enumerate()
        {
            center(
                c,
                mid,
                r.y + gap + i as i32 * 35,
                v,
                t.ink,
                if i == 0 { Face::Title } else { Face::Body },
            );
        }
    }
    pub(super) fn draw_space(&self, c: &mut Canvas<'_>) {
        let b = self.bounds;
        let t = self.palette();
        let mid = b.w / 2;
        if !self.space.open() {
            return;
        }
        c.round(b, 0, 0x101827, 158);
        match self.space.view {
            View::Grid => {
                let query: &str = if self.space.query.is_empty() {
                    "Uygulama ara"
                } else {
                    &self.space.query
                };
                let field = Rect::new(mid - 176, 22, 352, 36);
                c.round(field, 18, t.glass, 217);
                center(c, mid, 31, query, t.ink, Face::Body);
                for (i, id) in self.space.ids().enumerate() {
                    let a = cell(b, i);
                    if self.space.cursor == i {
                        c.round(a.pad(7), 16, 0xffffff, 58);
                    }
                    if let Some(&app) = APPS.get(id) {
                        icon(c, app, a);
                    } else {
                        super::tools::symbol(c, id - APPS.len(), a);
                    }
                    center(
                        c,
                        a.x + a.w / 2,
                        a.bottom() + 7,
                        title(id),
                        0xffffff,
                        Face::Small,
                    );
                }
                center(
                    c,
                    mid,
                    b.h - 48,
                    "F6  Pencereler     F7  Alan değiştir     F8  Widget     Esc  Kapat",
                    0xffffff,
                    Face::Body,
                );
            }
            View::Overview => {
                for i in 0..2 {
                    let a = Rect::new(mid - 160 + i * 160, 32, 152, 48);
                    c.round(
                        a,
                        14,
                        if self.space.second == (i == 1) {
                            t.accent
                        } else {
                            t.glass
                        },
                        255,
                    );
                    center(
                        c,
                        a.x + 76,
                        a.y + 14,
                        if i == 0 {
                            "Masaüstü 1"
                        } else {
                            "Masaüstü 2"
                        },
                        t.ink,
                        Face::Body,
                    );
                }
                if self.wm.windows.is_empty() {
                    center(
                        c,
                        mid,
                        b.h / 2,
                        "Bu alanda açık pencere yok",
                        0xffffff,
                        Face::Body,
                    );
                }
                for (i, w) in self.wm.windows.iter().enumerate() {
                    let a = card(b, i);
                    if self.space.cursor == i {
                        c.round(a.pad(3), 18, t.accent, 255);
                    }
                    c.round(a, 16, t.glass, 246);
                    icon(c, w.app, Rect::new(a.x + a.w / 2 - 23, a.y + 16, 46, 46));
                    center(c, a.x + a.w / 2, a.y + 70, w.app.title(), t.ink, Face::Bold);
                    if w.hidden {
                        center(c, a.x + a.w / 2, a.y + 96, "Küçültüldü", t.ink, Face::Small);
                    }
                }
            }
            View::Tool(_) | View::Preview(_) => {
                let a = self.space.frame(b);
                let mid = a.x + a.w / 2;
                c.shadow(a, 18, 16);
                c.round(a, 18, t.glass, 254);
                c.round(
                    Rect::new(a.x + 14, a.y + 12, 13, 13),
                    7,
                    golden::LIGHTS[0],
                    255,
                );
                if let View::Tool(n) = self.space.view {
                    self.draw_tool(c, n, a);
                } else if let View::Preview(id) = self.space.view {
                    let fs = &self.files.fs;
                    if let Ok(e) = fs.stat(id) {
                        center(c, mid, a.y + 10, &e.name, t.ink, Face::Bold);
                        let inner = Rect::new(a.x + 20, a.y + 46, a.w - 40, a.h - 68);
                        if let Some((w, h, data)) = super::preferences::ppm(fs, id) {
                            super::theme::cover(c, inner, w, h, data);
                        } else if e.directory {
                            center(
                                c,
                                mid,
                                a.y + 90,
                                &format!("{} öğe", fs.list(id).count()),
                                t.ink,
                                Face::Body,
                            );
                        } else if let Ok(data) = fs.open(id, false).and_then(|h| fs.read(h)) {
                            let text = core::str::from_utf8(data).unwrap_or("İkili dosya");
                            c.clipped(inner, |c| {
                                for (i, line) in text.lines().take(18).enumerate() {
                                    crate::graphics::font::draw(
                                        c,
                                        inner.x,
                                        inner.y + i as i32 * 21,
                                        line,
                                        t.ink,
                                        Face::Body,
                                    );
                                }
                            });
                        }
                    }
                }
            }
            View::Desk => {}
        }
    }
}
