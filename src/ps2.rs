use crate::system::{input, out};

pub enum Port {
    Keyboard,
    Auxiliary,
}

pub fn read() -> Option<(Port, u8)> {
    let status = input(0x64);
    if status & 1 == 0 {
        return None;
    }
    let byte = input(0x60);
    if status & 0xc0 != 0 {
        return None;
    }
    let port = if status & 0x20 != 0 {
        Port::Auxiliary
    } else {
        Port::Keyboard
    };
    Some((port, byte))
}

fn write(port: u16, value: u8) -> Option<()> {
    (0..100_000).find(|_| input(0x64) & 2 == 0)?;
    out(port, value);
    Some(())
}

fn response(aux: bool) -> Option<u8> {
    (0..100_000).find_map(|_| {
        let (port, byte) = read()?;
        (matches!(port, Port::Auxiliary) == aux).then_some(byte)
    })
}

pub fn mouse_command(byte: u8) -> Option<()> {
    for _ in 0..3 {
        write(0x64, 0xd4)?;
        write(0x60, byte)?;
        match response(true)? {
            0xfa => return Some(()),
            0xfe => continue,
            _ => return None,
        }
    }
    None
}

pub fn mouse_id() -> Option<u8> {
    mouse_command(0xf2)?;
    response(true)
}

pub fn init() -> Option<Option<u8>> {
    if input(0x64) == 0xff {
        return None;
    }
    // Quiesce both ports before reading the controller configuration.
    write(0x64, 0xad)?;
    write(0x64, 0xa7)?;
    for _ in 0..64 {
        if read().is_none() {
            break;
        }
    }
    write(0x64, 0x20)?;
    let config = response(false)?;
    write(0x64, 0x60)?;
    write(0x60, (config | 0x70) & !3)?;
    // Keep keyboard traffic out of mouse negotiation. Both devices use polling.
    write(0x64, 0xa8)?;
    let mouse = crate::mouse::negotiate();
    if mouse.is_none() {
        write(0x64, 0xa7)?;
    }
    write(0x64, 0xae)?;
    for _ in 0..3 {
        write(0x60, 0xf4)?;
        match response(false) {
            Some(0xfa) => return Some(mouse),
            Some(0xfe) => continue,
            _ => break,
        }
    }
    None
}
