use core::ptr;
#[used]
#[link_section = ".requests"]
static mut MAP: [u64; 6] = [
    0xc7b1dd30df4c8b88,
    0x0a82e883a194f07b,
    0x67cf3d9d378a806f,
    0xe304acdfc50c3c62,
    0,
    0,
];
#[repr(C)]
struct Map {
    revision: u64,
    count: usize,
    entries: *const *const Entry,
}
#[repr(C)]
struct Entry {
    base: u64,
    length: u64,
    kind: u64,
}

pub fn totals() -> Option<(u64, u64)> {
    let mut ram = 0u64;
    let mut usable = 0u64;
    // Limine v9 owns this pointer table. No bootloader memory is reclaimed.
    unsafe {
        let map = (ptr::addr_of!(MAP[5]).read_volatile() as *const Map).as_ref()?;
        if map.entries.is_null() || map.count == 0 {
            return None;
        }
        for i in 0..map.count {
            let e = (*map.entries.add(i)).as_ref()?;
            // Usable, ACPI, loader and kernel RAM. Exclude reserved/MMIO and video.
            if matches!(e.kind, 0 | 2 | 3 | 5 | 6) {
                ram = ram.checked_add(e.length)?;
            }
            if e.kind == 0 {
                usable = usable.checked_add(e.length)?;
            }
        }
    }
    Some((ram, usable))
}
