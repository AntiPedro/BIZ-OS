use super::window_manager::App;
use crate::graphics::canvas::{Canvas, Rect};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Scene {
    pub front: Option<(App, Rect)>,
    pub windows: usize,
    pub visible: usize,
    pub popup: Option<Rect>,
    pub notice: bool,
    pub selection: usize,
    pub theme: (usize, u32, u32),
}
#[derive(Default)]
pub(super) struct Animator {
    fade: Option<(Rect, u64, u64)>,
    last: u64,
    shrink: Option<Rect>,
    slot: Option<Rect>,
    frames: u64,
    cost: u64,
    pub drag: Option<Rect>,
}
// Standard ease curve (0.25, 0.10, 0.25, 1). Invert the time
// coordinate by bisection; the kernel needs no floating-point state.
fn remaining(t: u64) -> u8 {
    let cubic = |u: u64, a: u64, b: u64| {
        let v = 256 - u;
        (3 * v * v * u * a + 3 * v * u * u * b + u * u * u * 256) >> 24
    };
    let (mut lo, mut hi) = (0, 256);
    while lo < hi {
        let mid = u64::midpoint(lo, hi);
        if cubic(mid, 64, 64) < t {
            lo = mid + 1
        } else {
            hi = mid
        }
    }
    ((256 - cubic(lo, 26, 256)) * 255 / 256) as u8
}
impl Animator {
    pub fn area(&self) -> Option<Rect> {
        self.fade.map(|(r, _, _)| r)
    }
    pub fn change(
        &mut self,
        c: &mut Canvas<'_>,
        old: Scene,
        new: Scene,
        now: u64,
        slot: Option<Rect>,
    ) {
        let b = c.bounds;
        self.slot = slot;
        self.shrink = if old.visible > new.visible && old.windows == new.windows {
            old.front
                .map(|(_, r)| r.intersect(b))
                .filter(|r| r.w > 0 && r.h > 0)
        } else {
            None
        };
        let (area, duration) = if let Some(r) = self.shrink {
            (r.union(slot.unwrap_or(r)).pad(18), 30)
        } else if old.theme != new.theme {
            (b, 22)
        } else if old.front != new.front || old.windows != new.windows {
            let r = match (old.front, new.front) {
                (Some((_, a)), Some((_, b))) => a.union(b),
                (Some((_, r)), None) | (None, Some((_, r))) => r,
                _ => return,
            };
            (r.pad(22), 14)
        } else if old.popup != new.popup {
            let Some(r) = new.popup.or(old.popup) else {
                return;
            };
            (r.pad(20), 15)
        } else if old.notice != new.notice {
            (Rect::new((b.w - 480) / 2, 32, 480, 60), 12)
        } else if old.selection != new.selection {
            (Rect::new(0, 28, b.w, b.h - 28), 8)
        } else {
            return;
        };
        let area = b.intersect(area);
        c.snapshot(area);
        self.fade = Some((area, now, duration));
        self.last = now;
        self.frames = 0;
        self.cost = 0;
        crate::serial::send("FADE START\n");
    }
    pub fn advance(&mut self, now: u64, period: u64) -> Option<Rect> {
        let (r, start, duration) = self.fade?;
        // Pace animation work to PIT time, independent of input polling.
        // Quantize a 100 Hz PIT to 60 update slots/s without blocking input.
        if now.saturating_sub(start) < duration
            && (now.saturating_sub(self.last) < period
                || now.saturating_sub(start) * 3 / 5 == self.last.saturating_sub(start) * 3 / 5)
        {
            return None;
        }
        self.last = now;
        if now.saturating_sub(start) >= duration {
            self.fade = None;
            use core::fmt::Write;
            let _ = writeln!(
                crate::serial::Log,
                "FADE END frames={} ticks={} render_ticks={}",
                self.frames,
                now.saturating_sub(start),
                self.cost
            );
        }
        Some(r)
    }
    pub fn record(&mut self, cost: u64) {
        if self.fade.is_some() {
            self.frames += 1;
            self.cost += cost;
        }
    }
    pub fn paint(&self, c: &mut Canvas<'_>) {
        if let Some((r, start, duration)) = self.fade {
            let t = self.last.saturating_sub(start).min(duration) * 256 / duration;
            if let Some(src) = self.shrink {
                let slot = self.slot.unwrap_or(src);
                let frame = t as usize / 8;
                let alpha = super::golden::FADE[frame];
                // Each band shares both boundary samples with its neighbours.
                let edge = |n: i32, k: i32| {
                    let y = src.y + src.h * n / 32;
                    y + (slot.y + slot.h * n / 32 - y) * k / 1024
                };
                for j in 0..32 {
                    let (k, a, b) = super::golden::STRIPS[frame * 32 + j as usize];
                    let left = src.x + (slot.x - src.x) * k / 1024;
                    let right = src.right() + (slot.right() - src.right()) * k / 1024;
                    let top = edge(j, a);
                    let y = src.h * j / 32;
                    c.composite(
                        Rect::new(src.x, src.y + y, src.w, src.h * (j + 1) / 32 - y),
                        Rect::new(left, top, right - left, edge(j + 1, b) - top),
                        alpha,
                    );
                }
            } else {
                c.composite(r, r, remaining(t));
            }
        }
    }
}
