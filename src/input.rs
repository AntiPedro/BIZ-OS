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
    keyboard: Decoder,
    pub mouse: Mouse,
}

impl Input {
    pub fn new(size: (usize, usize)) -> Option<Self> {
        Some(Self {
            keyboard: Decoder::default(),
            mouse: Mouse::new(ps2::init()?, size),
        })
    }
    pub fn text_layout(&mut self, tr: bool) {
        self.keyboard.turkish = tr;
    }
    pub fn poll(&mut self) -> Option<Event> {
        match ps2::read()? {
            (Port::Keyboard, b) => self.keyboard.decode(b).map(Event::Key),
            (Port::Auxiliary, b) => self.mouse.decode(b).map(Event::Pointer),
        }
    }
}
