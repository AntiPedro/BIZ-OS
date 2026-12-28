#![no_std]
#![no_main]

mod commands;
mod font;
mod framebuffer;
mod keyboard;
mod memory;
mod serial;
mod system;
mod terminal;

use core::{fmt::Write, panic::PanicInfo, ptr};
use framebuffer::Screen;
use keyboard::{Decoder, Key};
use terminal::{Terminal, RED};

// Limine v9 protocol, base revision 3. The loader patches writable requests.
#[used]
#[link_section = ".requests_start"]
static START: [u64; 4] = [
    0xf6b8f4b39de7d1ae,
    0xfab91a6940fcb9cf,
    0x785c6ed015d3e316,
    0x181e920a7852b9d9,
];

#[used]
#[link_section = ".requests"]
static mut BASE: [u64; 3] = [0xf9562b2d5c95a6c8, 0x6a7b384944536bdc, 3];

#[used]
#[link_section = ".requests"]
static mut VIDEO: [u64; 6] = [
    0xc7b1dd30df4c8b88,
    0x0a82e883a194f07b,
    0x9d5827dcd881dd75,
    0xa3148604f6fab11b,
    0,
    0,
];

#[used]
#[link_section = ".requests_end"]
static END: [u64; 2] = [0xadc0e0531bb10d03, 0x9572709f31764c62];

#[repr(C)]
struct Response {
    revision: u64,
    count: u64,
    buffers: *const *const Screen,
}

fn screen() -> Option<&'static Screen> {
    // Limine writes these fields before entry. Keep its mappings for the kernel lifetime.
    unsafe {
        if ptr::addr_of!(BASE[2]).read_volatile() != 0 {
            return None;
        }
        let video = (ptr::addr_of!(VIDEO[5]).read_volatile() as *const Response).as_ref()?;
        if video.count == 0 || video.buffers.is_null() {
            return None;
        }
        (*video.buffers).as_ref().filter(|s| s.valid())
    }
}
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(serial::Log, "PANIC: {info}");
    if let Some(display) = screen() {
        let mut t = Terminal::new(display);
        t.show(RED, "Bız OS / KERNEL PANIC\n\n");
        let _ = writeln!(t, "{info}\n\nCPU halted. Reset the virtual machine.");
    }
    system::halt()
}
#[no_mangle]
pub extern "C" fn _start() -> ! {
    serial::init();
    let mut sys = system::System::new();
    let mut term = Terminal::new(screen().expect("No supported framebuffer"));
    assert!(keyboard::init(), "PS/2 keyboard initialization failed");
    term.banner();
    let mut decoder = Decoder::default();
    // ASCII input only. The buffer fits even the smallest supported screen.
    let mut bytes = [0u8; 256];
    let mut len = 0;
    term.prompt();
    serial::send("\nTERMINAL READY\n");
    loop {
        sys.update();
        match keyboard::poll(&mut decoder) {
            Some(Key::Text(ch)) if len < bytes.len() && ch.is_ascii() => {
                bytes[len] = ch as u8;
                len += 1;
                term.edit(ch);
            }
            Some(Key::Backspace) if len > 0 => {
                len -= 1;
                term.erase();
            }
            Some(Key::Enter) => {
                term.submit();
                let line = core::str::from_utf8(&bytes[..len]).expect("ASCII input");
                commands::run(&mut term, line, &sys);
                len = 0;
                term.prompt();
            }
            _ => core::hint::spin_loop(),
        }
    }
}
