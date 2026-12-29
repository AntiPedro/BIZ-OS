use super::Desktop;
use crate::{
    graphics::{
        canvas::{Canvas, Rect},
        font::Face,
    },
    input::Event,
    keyboard::Key,
    serial,
    ui::label::{center, label},
};
use alloc::{collections::VecDeque, format, string::String};

#[derive(Default)]
pub(super) struct Session {
    history: VecDeque<String>,
    pub(super) guest: bool,
    pub panel: bool,
    locked: bool,
    pin: Option<[u8; 4]>,
    digits: [u8; 4],
    len: usize,
    retry: u64,
}
impl Session {
    pub(super) fn owner(&self) -> bool {
        !self.guest
    }
    pub(super) fn name(&self) -> &'static str {
        if self.guest {
            "guest"
        } else {
            "owner"
        }
    }
    pub(super) fn secured(&self) -> bool {
        self.pin.is_some()
    }
    pub fn push(&mut self, text: &str) {
        if self.history.len() == 8 {
            self.history.pop_front();
        }
        self.history.push_front(text.into());
    }
    pub fn toggle(&mut self) {
        self.panel = !self.panel;
        serial::send(if self.panel {
            "NOTICES OPEN\n"
        } else {
            "NOTICES CLOSED\n"
        });
    }
    pub fn panel_rect(b: Rect) -> Rect {
        Rect::new(b.w - 354, 34, 342, 386)
    }
    pub fn draw_panel(&self, c: &mut Canvas<'_>, t: super::theme::Theme) {
        let r = Self::panel_rect(c.bounds);
        c.shadow(r, 18, 12);
        c.lens(r, 18, t.glass, |_| 0);
        c.round(r, 18, t.glass, 208);
        label(c, r.x + 18, r.y + 18, "Bildirimler", t.ink);
        label(c, r.right() - 83, r.y + 18, "Temizle", t.accent);
        if self.history.is_empty() {
            label(c, r.x + 18, r.y + 66, "Bildirim yok", t.ink);
        }
        for (i, item) in self.history.iter().enumerate() {
            let b = Rect::new(r.x + 10, r.y + 48 + i as i32 * 41, r.w - 20, 37);
            c.round(b, 10, t.ink, 20);
            c.clipped(b, |c| label(c, b.x + 9, b.y + 10, item, t.ink));
        }
    }
    pub fn panel_click(&mut self, b: Rect, x: i32, y: i32) {
        let r = Self::panel_rect(b);
        if !r.contains(x, y) {
            self.toggle();
        } else if y < r.y + 44 && x >= r.right() - 90 {
            self.history.clear();
            serial::send("NOTICES CLEARED\n");
        }
    }
    fn paint_lock(&self, c: &mut Canvas<'_>, now: u64) {
        let b = c.bounds;
        c.restore(b);
        c.round(b, 0, 0x091427, 129);
        let x = b.w / 2;
        let y = b.h / 2;
        if let Some((h, m, _)) = crate::scheduler::time() {
            center(
                c,
                x,
                y - 134,
                &format!("{:02}:{m:02}", (h + 3) % 24),
                0xffffff,
                Face::Title,
            );
        }
        let card = Rect::new(x - 184, y - 85, 368, 184);
        c.shadow(card, 22, 12);
        c.lens(card, 22, 0x101725, |_| 0);
        c.round(card, 22, 0x111823, 193);
        center(
            c,
            x,
            y - 57,
            &format!("Bız OS   /   {}", self.name()),
            0xffffff,
            Face::Title,
        );
        let msg = if now < self.retry {
            "Yanlış PIN. Üç saniye bekleyin."
        } else if self.locked {
            "Oturumu açmak için PIN girin"
        } else {
            "Bu oturum için dört rakam seçin"
        };
        center(c, x, y - 16, msg, 0xffffff, Face::Body);
        for i in 0..4 {
            c.round(
                Rect::new(x - 41 + i * 24, y + 16, 11, 11),
                5,
                0xffffff,
                if i < self.len as i32 { 255 } else { 65 },
            );
        }
        center(
            c,
            x,
            y + 55,
            if self.locked {
                "Enter ile giriş"
            } else {
                "Enter ile kilitle   /   Esc ile iptal"
            },
            0xe4ebff,
            Face::Small,
        );
        c.present(b);
    }
}
impl Desktop<'_> {
    // A RAM-only privacy lock. Never send input digits to serial or VFS.
    pub(super) fn lock(
        &mut self,
        c: &mut Canvas<'_>,
        input: &mut crate::input::Input,
        sys: &mut crate::system::System,
        gpu: &mut Option<crate::graphics::virtio_gpu::Gpu>,
    ) {
        self.session.panel = false;
        self.menu = None;
        self.search = None;
        self.wm.drag = None;
        self.interaction = Default::default();
        self.dock.cancel_press();
        let s = &mut self.session;
        s.locked = s.pin.is_some();
        s.len = 0;
        input.text_layout(false);
        serial::send(if s.locked {
            "SESSION LOCKED\n"
        } else {
            "SESSION SETUP\n"
        });
        let mut refresh = true;
        let mut last = 0;
        loop {
            sys.service();
            let now = crate::timer::ticks();
            if s.retry != 0 && now >= s.retry {
                s.retry = 0;
                refresh = true;
                serial::send("SESSION RETRY READY\n");
            }
            if refresh || now / 100 != last {
                s.paint_lock(c, now);
                if let Some(device) = gpu {
                    if !device.flush(c, c.bounds) {
                        serial::send("GPU MIRROR STOPPED\n");
                        *gpu = None;
                    }
                }
                last = now / 100;
                refresh = false;
            }
            if let Some(Event::Key(key)) = input.poll() {
                if now < s.retry {
                    continue;
                }
                match key {
                    Key::Escape if !s.locked => break,
                    Key::Backspace => s.len = s.len.saturating_sub(1),
                    Key::Text(ch) if ch.is_ascii_digit() && s.len < 4 => {
                        s.digits[s.len] = ch as u8;
                        s.len += 1;
                    }
                    Key::Enter if s.len == 4 => {
                        if let Some(pin) = s.pin {
                            if pin == s.digits {
                                break;
                            }
                            s.retry = now + 300;
                            serial::send("SESSION DENIED\n");
                        } else {
                            s.pin = Some(s.digits);
                            s.locked = true;
                            serial::send("SESSION LOCKED\n");
                        }
                        s.len = 0;
                        s.digits.fill(0);
                    }
                    _ => continue,
                }
                refresh = true;
            } else if input.idle() && (input.ps2 || crate::timer::ticks() > 0) {
                // IRQ0 is enabled and continues scheduling jobs while locked.
                unsafe { core::arch::asm!("hlt", options(nomem, nostack)) }
            }
        }
        s.digits.fill(0);
        s.len = 0;
        s.locked = false;
        serial::send("SESSION RESUMED\n");
    }
}
