use super::window_manager::App;
use crate::graphics::canvas::{Canvas, Rect};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Scene {
    pub front: Option<(App, Rect)>,
    pub windows: usize,
    pub popup: Option<Rect>,
    pub notice: bool,
    pub selection: usize,
    pub theme: (usize, u32, u32),
}
#[derive(Default)]
pub(super) struct Animator {
    fade: Option<(Rect, u64, u64)>,
    last: u64,
    pub drag: Option<Rect>,
}
impl Animator {
    pub fn change(&mut self, c: &mut Canvas<'_>, old: Scene, new: Scene, now: u64) {
        let b = c.bounds;
        let (area, duration) = if old.theme != new.theme {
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
            (r.pad(20), 9)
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
            crate::serial::send("FADE END\n");
        }
        Some(r)
    }
    pub fn paint(&self, c: &mut Canvas<'_>) {
        if let Some((r, start, duration)) = self.fade {
            let t = self.last.saturating_sub(start).min(duration) * 256 / duration;
            let alpha = ((256 - t).pow(3) * 255) >> 24;
            c.composite(r, r, alpha as u8);
        }
    }
}
