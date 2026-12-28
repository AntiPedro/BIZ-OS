#![no_std]
#![no_main]

use core::{arch::asm, panic::PanicInfo, ptr};

const MESSAGE: &str = "Bız OS Kernel v0.1 - Hello World";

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

// Only the prefix of the bootloader's framebuffer descriptor is used.
#[repr(C)]
struct Screen {
    address: *mut u8,
    width: usize,
    height: usize,
    pitch: usize,
    bpp: u16,
    model: u8,
}

fn debug(line: &str) {
    for byte in line.bytes().chain([b'\n']) {
        unsafe { asm!("out dx, al", in("dx") 0xe9u16, in("al") byte) }
    }
}

fn halt(line: &str) -> ! {
    debug(line);
    loop {
        unsafe { asm!("cli", "hlt") }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    halt("PANIC")
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    // Limine supplies the response pointer in the final request word before entry.
    let screen = unsafe {
        if ptr::addr_of!(BASE[2]).read_volatile() != 0 {
            halt("Unsupported Limine revision");
        }
        let response = ptr::addr_of!(VIDEO[5]).read_volatile() as *const Response;
        if response.is_null() || (*response).count == 0 || (*response).buffers.is_null() {
            halt("No framebuffer");
        }
        (*(*response).buffers).as_ref().unwrap()
    };
    if screen.bpp != 32
        || screen.model != 1
        || screen.address.is_null()
        || screen.width < MESSAGE.chars().count() * 18 + 32
        || screen.height < 48
        || screen.pitch < screen.width * 4
    {
        halt("Unsupported framebuffer");
    }
    for (index, ch) in MESSAGE.chars().enumerate() {
        for (column, bits) in glyph(ch).into_iter().enumerate() {
            for row in 0..7 {
                if bits & (1 << row) == 0 {
                    continue;
                }
                for dy in 0..3 {
                    for dx in 0..3 {
                        let x = 16 + index * 18 + column * 3 + dx;
                        let y = 16 + row * 3 + dy;
                        let offset = y * screen.pitch + x * 4;
                        // White pixels in the mapped 32-bit RGB framebuffer.
                        for channel in 0..3 {
                            unsafe { screen.address.add(offset + channel).write_volatile(255) }
                        }
                    }
                }
            }
        }
    }
    halt(MESSAGE)
}

// Five columns, least significant bit at the top.
fn glyph(ch: char) -> [u8; 5] {
    match ch {
        'B' => [127, 73, 73, 73, 54],
        'ı' => [0, 68, 124, 64, 0],
        'z' => [68, 100, 84, 76, 68],
        'O' => [62, 65, 65, 65, 62],
        'S' => [38, 73, 73, 73, 50],
        'K' => [127, 8, 20, 34, 65],
        'e' => [56, 84, 84, 84, 24],
        'r' => [124, 8, 4, 4, 8],
        'n' => [124, 8, 4, 4, 120],
        'l' => [0, 65, 127, 64, 0],
        'v' => [28, 32, 64, 32, 28],
        '0' => [62, 81, 73, 69, 62],
        '.' => [0, 96, 96, 0, 0],
        '1' => [0, 66, 127, 64, 0],
        '-' => [8; 5],
        'H' => [127, 8, 8, 8, 127],
        'o' => [56, 68, 68, 68, 56],
        'W' => [63, 64, 56, 64, 63],
        'd' => [56, 68, 68, 72, 127],
        ' ' => [0; 5],
        _ => halt("Missing glyph"),
    }
}
