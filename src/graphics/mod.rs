pub mod canvas;
pub(crate) mod color;
pub mod cursor;
pub mod font;
pub mod framebuffer;
mod primitives;
pub(crate) use primitives::aa_line;
mod text;
pub(crate) mod virtio_gpu;

use crate::{
    input::{Event, Input},
    keyboard::Key,
    memory::Frames,
    mouse::Pointer,
    serial,
    system::System,
};
use alloc::{format, string::String};
use canvas::{Canvas, Rect};
use color::{ACTIVE, BACKGROUND, EDGE, FILL, TEXT};
use core::fmt::Write;
use framebuffer::Screen;

// Paint in ascending z order, hit-test in reverse. No window manager yet.
struct Layer {
    area: Rect,
    label: &'static str,
}
const LAYERS: [Layer; 3] = [
    Layer {
        area: Rect::new(32, 216, 140, 40),
        label: "Left",
    },
    Layer {
        area: Rect::new(188, 216, 140, 40),
        label: "Right",
    },
    Layer {
        area: Rect::new(344, 216, 140, 40),
        label: "Middle",
    },
];
const PANEL: Rect = Rect::new(24, 204, 590, 94);
const ENTRY: Rect = Rect::new(24, 330, 590, 28);

fn scene(c: &mut Canvas<'_>) {
    c.fill(c.bounds, BACKGROUND);
    c.text(
        32,
        24,
        &format!("Bız OS  {} x {}  32 bpp", c.bounds.w, c.bounds.h),
        TEXT,
    );
    c.outline(Rect::new(32, 84, 96, 84), EDGE);
    c.fill(Rect::new(164, 84, 96, 84), FILL);
    c.circle(340, 126, 42, EDGE);
    c.line((420, 168), (520, 84), EDGE);
    c.text(32, 184, "Click a box to focus it.", TEXT);
    c.text(32, 306, "Type exit and press Enter to return.", EDGE);
}

fn panel(c: &mut Canvas<'_>, p: Pointer, focus: Option<usize>, counts: [u32; 3]) {
    c.clipped(PANEL, |c| {
        c.fill(PANEL, BACKGROUND);
        for (i, layer) in LAYERS.iter().enumerate() {
            let r = layer.area;
            if p.buttons & (1 << i) != 0 {
                c.fill(r, ACTIVE)
            }
            c.outline(r, if focus == Some(i) { TEXT } else { EDGE });
            c.clipped(r, |c| {
                c.text(
                    r.x + 6,
                    r.y + 10,
                    &format!("{} {}", layer.label, counts[i]),
                    TEXT,
                )
            });
        }
        c.text(
            32,
            270,
            &format!("X {}  Y {}  Wheel {}", p.x, p.y, p.wheel),
            TEXT,
        );
    });
}

pub fn run(screen: &Screen, frames: &mut Frames, input: &mut Input, sys: &mut System) -> bool {
    let Some(mut c) = Canvas::capture(screen, frames) else {
        return false;
    };
    test_scene(&mut c, input, sys);
    c.finish(frames);
    true
}

pub fn test_scene(c: &mut Canvas<'_>, input: &mut Input, sys: &mut System) {
    let mut previous = input.mouse.state;
    let mut focus = None;
    let mut counts = [0u32; 3];
    let mut command = String::new();
    scene(c);
    panel(c, previous, focus, counts);
    c.present(c.bounds);
    cursor::draw(c, previous);
    serial::send("GRAPHICS READY\n");
    loop {
        sys.service();
        match input.poll() {
            Some(Event::Pointer(p)) => {
                cursor::erase(c, previous);
                let pressed = p.buttons & !previous.buttons;
                if pressed != 0 {
                    focus = LAYERS.iter().rposition(|l| l.area.contains(p.x, p.y));
                    for (i, n) in counts.iter_mut().enumerate() {
                        if pressed & (1 << i) != 0 {
                            *n = n.saturating_add(1)
                        }
                    }
                }
                panel(c, p, focus, counts);
                c.present(PANEL);
                cursor::draw(c, p);
                if p.buttons != previous.buttons || p.wheel != previous.wheel {
                    let _ = writeln!(
                        serial::Log,
                        "POINTER buttons={} wheel={}",
                        p.buttons,
                        p.wheel
                    );
                }
                if p.x != previous.x || p.y != previous.y {
                    let _ = writeln!(serial::Log, "MOVE {} {}", p.x, p.y);
                }
                previous = p;
            }
            Some(Event::Key(key)) => {
                match key {
                    Key::Enter if command.trim().eq_ignore_ascii_case("exit") => break,
                    Key::Enter => command.clear(),
                    Key::Backspace => {
                        command.pop();
                    }
                    Key::Text(ch) if command.len() < 32 => command.push(ch),
                    _ => continue,
                }
                c.fill(ENTRY, BACKGROUND);
                c.text(32, 332, &command, TEXT);
                c.present(ENTRY);
                cursor::draw(c, previous);
            }
            None => {
                core::hint::spin_loop();
                continue;
            }
        }
    }
    serial::send("TERMINAL RESTORED\n");
}
