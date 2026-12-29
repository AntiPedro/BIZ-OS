use crate::ps2::{mouse_command as send, mouse_id};

pub fn negotiate() -> Option<u8> {
    send(0xf5)?;
    send(0xf6)?;
    // IntelliMouse sample-rate handshake. A standard device reports ID 0.
    for rate in [200, 100, 80] {
        send(0xf3)?;
        send(rate)?;
    }
    let id = mouse_id()?;
    if !matches!(id, 0 | 3 | 4) {
        return None;
    }
    send(0xf4)?;
    Some(id)
}

#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub x: i32,
    pub y: i32,
    pub buttons: u8,
    pub wheel: i32,
}

pub struct Mouse {
    pub id: Option<u8>,
    pub state: Pointer,
    pub speed: i32,
    packet: [u8; 4],
    count: usize,
    max: (i32, i32),
}

impl Mouse {
    pub fn new(id: Option<u8>, (width, height): (usize, usize)) -> Self {
        Self {
            id,
            state: Pointer {
                x: (width / 2) as i32,
                y: (height / 2) as i32,
                ..Pointer::default()
            },
            speed: 100,
            packet: [0; 4],
            count: 0,
            max: (width as i32 - 1, height as i32 - 1),
        }
    }

    pub fn viewport(&mut self, w: i32, h: i32) {
        self.max = (w - 1, h - 1);
        self.state.x = self.state.x.min(w - 1);
        self.state.y = self.state.y.min(h - 1);
    }
    pub fn decode(&mut self, byte: u8) -> Option<Pointer> {
        let id = self.id?;
        if self.count == 0 && byte & 8 == 0 {
            return None;
        }
        self.packet[self.count] = byte;
        self.count += 1;
        if self.count < if id == 0 { 3 } else { 4 } {
            return None;
        }
        self.count = 0;
        let [flags, x, y, z] = self.packet;
        let p = &mut self.state;
        p.buttons = flags & 7;
        // Nine-bit two's complement. Ignore overflow on the affected axis only.
        if flags & 64 == 0 {
            let dx = i32::from(x) - i32::from(flags & 16) * 16;
            p.x = p
                .x
                .saturating_add((dx * self.speed / 100).abs().max(dx.signum().abs()) * dx.signum())
                .clamp(0, self.max.0);
        }
        if flags & 128 == 0 {
            let dy = i32::from(y) - i32::from(flags & 32) * 8;
            p.y = p
                .y
                .saturating_sub((dy * self.speed / 100).abs().max(dy.signum().abs()) * dy.signum())
                .clamp(0, self.max.1);
        }
        let dz = match id {
            3 => z as i8,
            4 => ((z << 4) as i8) >> 4,
            _ => 0,
        };
        p.wheel = p.wheel.saturating_add(i32::from(dz));
        Some(*p)
    }
}
