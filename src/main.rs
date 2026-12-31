#![no_std]
#![no_main]

extern crate alloc;

mod audio;
mod biz;
mod commands;
mod desktop;
mod devices;
mod editor;
mod graphics;
mod heap;
mod input;
mod interrupts;
mod keyboard;
mod memory;
mod mouse;
#[cfg(feature = "net-tests")]
mod network;
mod paging;
mod process;
mod ps2;
mod scheduler;
mod serial;
mod smp;
mod storage;
mod system;
mod terminal;
mod timer;
mod tools;
mod ui;
mod user;
mod vfs;

use core::{fmt::Write, panic::PanicInfo, ptr};
use graphics::framebuffer::Screen;
use input::{Event, Input};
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
    // Fatal diagnostics never resume; prevent further IRQs on this stack.
    unsafe { core::arch::asm!("cli") };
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
    interrupts::init();
    let mut sys = system::System::new();
    let display = screen().expect("No supported framebuffer");
    devices::Device::Display.set(true);
    // This is the only allocator initialization, on the boot CPU.
    let mut frames = unsafe { memory::Frames::init() };
    frames.check();
    paging::map_heap(&mut frames);
    // All arena pages are now mapped and no previous heap client exists.
    unsafe { heap::start() };
    process::init(&mut frames);
    timer::start();
    smp::start(display.dimensions());
    sys.scheduler.start();
    sys.audio = devices::Device::Audio.attach(|| audio::Audio::attach(&mut frames));
    #[cfg(feature = "scheduler-tests")]
    {
        process::check();
        desktop::check_calculator();
    }
    #[cfg(feature = "disk-tests")]
    {
        vfs::check();
        storage::check();
    }
    #[cfg(feature = "net-tests")]
    network::probe(&mut frames, &mut sys.page);
    let mut term = Terminal::new(display);
    let mut input = Input::new(display.dimensions());
    devices::Device::Keyboard.set(input.ps2);
    devices::Device::Mouse.set(input.mouse.id.is_some());
    display.describe(&mut serial::Log);
    if let Some(mut canvas) = graphics::canvas::Canvas::capture(display, &mut frames) {
        smp::report();
        desktop::run(&mut canvas, term, &mut input, &mut sys, &mut frames)
    }
    serial::send("Desktop buffers unavailable, using text mode\n");
    let mut fs = biz::volume();
    term.banner();
    if !input.ps2 {
        term.show(
            terminal::GOLD,
            "PS/2 unavailable. Connect COM1 115200 8N1.\n",
        );
    }
    let mut editor = editor::Editor::default();
    term.prompt();
    serial::send("\nTERMINAL READY\n");
    loop {
        sys.service();
        if let Some(Event::Key(key)) = input.poll() {
            if let Some(line) = editor.handle(key) {
                term.redraw(&line, line.len());
                term.submit();
                commands::run(&mut term, &line, &mut sys, &mut frames, &mut input, &mut fs);
                term.prompt();
            } else {
                term.redraw(&editor.line, editor.cursor);
            }
        } else {
            core::hint::spin_loop();
        }
    }
}
