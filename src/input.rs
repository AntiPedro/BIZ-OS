use crate::{
    keyboard::{Decoder, Key},
    mouse::{Mouse, Pointer},
    ps2::{self, Port},
};

pub enum Event {
    Key(Key),
    Pointer(Pointer),
}

pub struct Input {
    pending: Option<Event>,
    pub keyboard: Decoder,
    pub mouse: Mouse,
}

impl Input {
    pub fn new(size: (usize, usize)) -> Option<Self> {
        Some(Self {
            pending: None,
            keyboard: Decoder::default(),
            mouse: Mouse::new(ps2::init()?, size),
        })
    }
    pub fn text_layout(&mut self, tr: bool) {
        self.keyboard.turkish = tr;
    }
    // Drain queued edits before repainting. Preserve the first mouse or
    // global shortcut event for the normal desktop dispatcher.
    pub fn terminal_key(&mut self) -> Option<Key> {
        for _ in 0..16 {
            match self.poll() {
                Some(Event::Key(
                    key @ (Key::Text(_)
                    | Key::Left
                    | Key::Right
                    | Key::Delete
                    | Key::Backspace
                    | Key::Enter),
                )) => return Some(key),
                Some(event) => {
                    self.pending = Some(event);
                    break;
                }
                None if crate::system::input(0x64) & 1 == 0 => break,
                None => {}
            }
        }
        None
    }

    // Bound the latency of a burst without dropping button edges, wheel or keys.
    pub fn desktop_event(&mut self) -> Option<Event> {
        let mut point = match self.poll()? {
            Event::Pointer(p) if p.wheel == 0 => p,
            other => return Some(other),
        };
        for _ in 0..24 {
            if crate::system::input(0x64) & 1 == 0 {
                break;
            }
            match self.poll() {
                Some(Event::Pointer(p)) if p.buttons == point.buttons && p.wheel == 0 => point = p,
                Some(other) => {
                    self.pending = Some(other);
                    break;
                }
                None => {}
            }
        }
        Some(Event::Pointer(point))
    }
    pub fn poll(&mut self) -> Option<Event> {
        if self.pending.is_some() {
            return self.pending.take();
        }
        match ps2::read()? {
            (Port::Keyboard, b) => self.keyboard.decode(b).map(Event::Key),
            (Port::Auxiliary, b) => self.mouse.decode(b).map(Event::Pointer),
        }
    }
}
