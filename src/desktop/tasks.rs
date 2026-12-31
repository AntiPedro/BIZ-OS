use super::{theme::Theme, window_manager::App, Desktop};
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    process, serial,
    ui::{
        icon::icon,
        label::{center, label},
    },
};
use alloc::format;
use core::fmt::Write;

const MUTED: u32 = 0xbcbfc9;
pub(super) struct Tasks {
    rows: process::Snapshot,
    windows: bool,
    devices: bool,
    message: &'static str,
}
impl Default for Tasks {
    fn default() -> Self {
        Self {
            rows: process::snapshot(),
            windows: false,
            devices: false,
            message: "",
        }
    }
}
fn tab(r: Rect, windows: bool) -> Rect {
    Rect::new(r.x + 16 + 112 * i32::from(windows), r.y + 43, 110, 28)
}
fn hardware(r: Rect) -> Rect {
    Rect::new(r.x + 240, r.y + 43, 110, 28)
}
fn row(r: Rect, i: usize, windows: bool) -> Rect {
    let h = if windows {
        super::golden::MONITOR.0 + 2
    } else {
        58
    };
    Rect::new(r.x + 12, r.y + 101 + i as i32 * h, r.w - 24, h - 2)
}
fn action(b: Rect) -> Rect {
    Rect::new(b.right() - 106, b.y + (b.h - 24) / 2, 96, 24)
}
fn button(c: &mut Canvas<'_>, b: Rect, text: &str) {
    let a = action(b);
    c.round(a, 7, 0xff837a, 34);
    center(c, a.x + a.w / 2, a.y + 5, text, 0xffaba4, Face::Small);
}
impl Desktop<'_> {
    pub(super) fn refresh_tasks(&mut self) -> Option<Rect> {
        let w = self
            .wm
            .windows
            .iter()
            .find(|w| w.app == App::Tasks && !w.hidden)?;
        if self.tasks.devices || self.tasks.windows || !self.session.owner() {
            return None;
        }
        let next = process::snapshot();
        if self.tasks.rows == next {
            return None;
        }
        self.tasks.rows = next;
        Some(w.rect)
    }

    pub(super) fn task_click(&mut self, r: Rect, x: i32, y: i32) {
        for windows in [false, true] {
            if tab(r, windows).contains(x, y) {
                self.tasks.devices = false;
                self.tasks.windows = windows;
                self.tasks.message = "";
                return;
            }
        }
        if hardware(r).contains(x, y) {
            self.tasks.devices = true;
            self.tasks.windows = false;
            serial::send("DEVICE PANEL OPEN\n");
            return;
        }
        if self.tasks.devices {
            return;
        }
        if self.tasks.windows {
            let target = self
                .wm
                .windows
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, w)| w.app != App::Tasks)
                .enumerate()
                .find_map(|(i, (index, _))| {
                    let b = row(r, i, true);
                    b.contains(x, y)
                        .then_some((index, action(b).contains(x, y)))
                });
            if let Some((index, close)) = target {
                self.wm.focus(index);
                // Use the ordinary close path, including unsaved document checks.
                if close {
                    self.window_action(2);
                }
            }
            return;
        }
        if !self.session.owner() {
            return;
        }
        // Resolve the PID from the last rendered view. A recycled slot must
        // never redirect a click to its new owner.
        for (i, task) in self.tasks.rows.iter().enumerate() {
            if !action(row(r, i, false)).contains(x, y) {
                continue;
            }
            if task.stoppable() {
                self.tasks.message = if process::kill(task.pid).is_ok() {
                    let _ = writeln!(serial::Log, "TASK STOP PID={}", task.pid);
                    "Görev sonlandırıldı."
                } else {
                    "Görev artık çalışmıyor."
                };
            } else if task.pid == 1 {
                self.tasks.message = "Çekirdek korunuyor.";
                serial::send("TASK PROTECTED PID=1\n");
            }
            return;
        }
    }

    pub(super) fn draw_tasks(&self, c: &mut Canvas<'_>, r: Rect, t: Theme) {
        for (windows, name) in [(false, "Süreçler"), (true, "Pencereler")] {
            let a = tab(r, windows);
            c.round(
                a,
                8,
                t.accent,
                if !self.tasks.devices && self.tasks.windows == windows {
                    75
                } else {
                    12
                },
            );
            center(c, a.x + a.w / 2, a.y + 6, name, t.ink, Face::Body);
        }
        let h = hardware(r);
        c.round(h, 8, t.accent, if self.tasks.devices { 75 } else { 12 });
        center(c, h.x + h.w / 2, h.y + 6, "Aygıtlar", t.ink, Face::Body);
        label(
            c,
            r.x + 370,
            r.y + 49,
            &format!(
                "{} MiB RAM  /  {} MiB boş",
                self.ram / 1048576,
                self.free / 1048576
            ),
            t.ink,
        );
        let x = r.x + 24;
        let y = r.y + 79;
        if self.tasks.devices {
            for (i, device) in crate::devices::ALL.into_iter().enumerate() {
                let top = y + 18 + i as i32 * 39;
                c.round(Rect::new(x - 8, top - 6, r.w - 32, 32), 7, t.ink, 12);
                label(c, x, top, device.name(), t.ink);
                let status = match device.state() {
                    "online" => "Bağlı",
                    "offline" => "Bağlı değil",
                    "fault" => "Hata",
                    _ => "Sorgulanmadı",
                };
                label(c, x + 275, top, status, t.ink);
            }
            let (n, bytes) = crate::devices::gpu_stats();
            label(
                c,
                x,
                y + 264,
                &format!("VirtIO GPU   {n} aktarım   {} KiB", bytes / 1024),
                t.ink,
            );
            label(
                c,
                x,
                y + 294,
                &format!(
                    "Masaüstü   {} x {}   /   {} işlemci",
                    self.bounds.w,
                    self.bounds.h,
                    crate::smp::online_at_boot()
                ),
                t.ink,
            );
            return;
        }
        if !self.tasks.windows && !self.session.owner() {
            label(
                c,
                x,
                y,
                "Süreçler yalnızca sahip oturumunda görünür.",
                t.ink,
            );
            return;
        }
        if self.tasks.windows {
            label(c, x, y, "Uygulama", MUTED);
            label(c, x + 300, y, "Pencere durumu", MUTED);
            for (i, w) in self
                .wm
                .windows
                .iter()
                .rev()
                .filter(|w| w.app != App::Tasks)
                .enumerate()
            {
                let b = row(r, i, true);
                c.round(b, 6, t.ink, 12);
                icon(
                    c,
                    w.app,
                    Rect::new(r.x + super::golden::MONITOR.2, b.y + 2, 20, 20),
                );
                label(
                    c,
                    r.x + super::golden::MONITOR.1,
                    b.y + 4,
                    w.app.title(),
                    t.ink,
                );
                label(
                    c,
                    x + 300,
                    b.y + 7,
                    if w.hidden {
                        "Küçültüldü"
                    } else {
                        "Açık"
                    },
                    t.accent,
                );
                button(c, b, "Kapat");
            }
            if self.wm.windows.len() == 1 {
                label(c, x, y + 38, "Başka açık pencere yok.", MUTED);
            }
            label(
                c,
                x,
                r.bottom() - 28,
                "Pencereyi öne getirmek için satıra tıklayın.",
                MUTED,
            );
            return;
        }
        for (dx, title) in [
            (0, "PID"),
            (78, "Görev"),
            (290, "Durum"),
            (402, "Ayrılan RAM"),
            (532, "CPU / IRQ"),
        ] {
            label(c, x + dx, y, title, MUTED);
        }
        for (i, s) in self.tasks.rows.iter().enumerate() {
            if s.pid == 0 {
                continue;
            }
            let b = row(r, i, false);
            c.round(b, 8, t.ink, 13);
            let top = b.y + 8;
            c.clipped(Rect::new(x, top, 72, 21), |c| {
                label(c, x, top, &format!("{}", s.pid), t.accent)
            });
            c.clipped(Rect::new(x + 78, top, 206, 21), |c| {
                label(c, x + 78, top, s.name(), t.ink)
            });
            if s.user() {
                let access = if s.restricted { "özel" } else { "açık" };
                label(
                    c,
                    x + 78,
                    top + 21,
                    &format!("Ring 3 / IPC {}/{} {access}", s.pending, s.limit),
                    MUTED,
                );
            } else {
                label(c, x + 78, top + 21, "Ring 0", MUTED);
            }
            label(c, x + 290, top, s.status(), t.ink);
            if s.stoppable() {
                label(c, x + 290, top + 21, &format!("Sayaç: {}", s.result), MUTED);
            }
            if s.pid > 1 && !s.stoppable() {
                let detail = if s.fault == 0 {
                    format!("Son sayaç / sonuç: {}", s.result)
                } else {
                    format!("Hata #{}  Kod {}", s.fault, s.result)
                };
                label(c, x + 290, top + 21, &detail, MUTED);
            }
            if let Some(kib) = s.assigned_kib() {
                label(c, x + 402, top, &format!("{kib} KiB"), t.ink);
            } else {
                label(c, x + 402, top, "Ortak", MUTED);
            }
            c.clipped(Rect::new(x + 532, top, 75, 22), |c| {
                label(
                    c,
                    x + 532,
                    top,
                    &format!("{} ms", s.samples.saturating_mul(10)),
                    t.ink,
                )
            });
            label(c, x + 532, top + 21, &format!("{} IRQ", s.switches), MUTED);
            if s.stoppable() {
                button(c, b, "Sonlandır");
            } else if s.pid == 1 {
                let a = action(b);
                center(c, a.x + a.w / 2, a.y + 5, "Korumalı", t.accent, Face::Small);
            }
        }
        label(
            c,
            x,
            r.bottom() - 86,
            "RAM, göreve ayrılan yığın ve özel sayfaları gösterir.",
            MUTED,
        );
        label(
            c,
            x,
            r.bottom() - 62,
            "CPU süresi PIT örneklerinden tahmin edilir. PID 1 bekleme süresini de içerir.",
            MUTED,
        );
        label(c, x, r.bottom() - 32, self.tasks.message, t.accent);
    }
}
