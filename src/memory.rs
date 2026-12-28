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

#[used]
#[link_section = ".requests"]
static mut HHDM: [u64; 6] = [
    0xc7b1dd30df4c8b88,
    0x0a82e883a194f07b,
    0x48dcf1cb8ad2b852,
    0x63984e959a98244b,
    0,
    0,
];

pub const PAGE: u64 = 4096;

// A non-Clone token owns one frame. Only the allocator constructs tokens.
pub struct Frame(u64);
impl Frame {
    pub fn address(&self) -> u64 {
        self.0
    }
}

impl Map {
    fn entry(&self, index: usize) -> &Entry {
        assert!(index < self.count);
        // Limine's response and entries stay reserved throughout this boot.
        unsafe { (*self.entries.add(index)).as_ref().expect("Null map entry") }
    }
}

impl Entry {
    fn pages(&self) -> core::ops::Range<u64> {
        if self.kind != 0 {
            return 0..0;
        }
        let end = self.base.checked_add(self.length).expect("RAM overflow");
        let first = self.base.max(PAGE).next_multiple_of(PAGE);
        first..(end & !(PAGE - 1))
    }
}

pub struct Frames {
    map: &'static Map,
    pub offset: u64,
    index: usize,
    current: core::ops::Range<u64>,
    recycled: u64,
    pub mapped: u64,
    pub usable: u64,
    pub used: u64,
}

impl Frames {
    /// # Safety
    /// Call once on the boot CPU, before any usable RAM has been claimed.
    pub unsafe fn init() -> Self {
        // Protocol revision 3 maps usable RAM and loader tables via HHDM.
        let map = unsafe {
            (ptr::addr_of!(MAP[5]).read_volatile() as *const Map)
                .as_ref()
                .expect("No memory map")
        };
        let response = unsafe { ptr::addr_of!(HHDM[5]).read_volatile() as *const u64 };
        assert!(!response.is_null() && !map.entries.is_null());
        // The second response word is the physical direct-map offset.
        let offset = unsafe { response.add(1).read() };
        assert!(offset.is_multiple_of(PAGE) && offset != 0);
        let (mut mapped, mut usable, mut previous) = (0u64, 0u64, 0u64);
        for i in 0..map.count {
            let e = map.entry(i);
            let end = e.base.checked_add(e.length).expect("Invalid memory extent");
            if matches!(e.kind, 0 | 2 | 3 | 5 | 6) {
                mapped = mapped.checked_add(e.length).expect("RAM overflow");
            }
            if e.kind == 0 {
                // Limine guarantees sorted, non-overlapping usable regions.
                assert!(e.base >= previous && offset.checked_add(end).is_some());
                for j in 0..map.count {
                    let other = map.entry(j);
                    if other.kind != 0 && other.length != 0 {
                        let limit = other
                            .base
                            .checked_add(other.length)
                            .expect("Region overflow");
                        assert!(end <= other.base || e.base >= limit, "Reserved RAM overlap");
                    }
                }
                previous = end;
                let pages = e.pages();
                usable += pages.end.saturating_sub(pages.start);
            }
        }
        Self {
            map,
            offset,
            index: 0,
            current: 0..0,
            recycled: 0,
            mapped,
            usable,
            used: 0,
        }
    }

    pub fn take(&mut self) -> Option<Frame> {
        let address = if self.recycled != 0 {
            let head = self.recycled;
            // Only returned frames contain links; no live clients own them.
            self.recycled = unsafe { ((head + self.offset) as *const u64).read() };
            head
        } else {
            while self.current.is_empty() {
                if self.index == self.map.count {
                    return None;
                }
                self.current = self.map.entry(self.index).pages();
                self.index += 1;
            }
            let head = self.current.start;
            self.current.start += PAGE;
            head
        };
        self.used += PAGE;
        // Fresh ownership permits clearing the entire frame before exposure.
        unsafe { ((address + self.offset) as *mut u8).write_bytes(0, PAGE as usize) };
        Some(Frame(address))
    }

    pub(crate) fn release(&mut self, frame: Frame) {
        // Consuming the exclusive token prevents a second release.
        unsafe { ((frame.0 + self.offset) as *mut u64).write(self.recycled) };
        self.recycled = frame.0;
        self.used -= PAGE;
    }

    pub fn check(&mut self) {
        let before = self.used;
        let a = self.take().expect("No usable frames");
        let b = self.take().expect("Need two frames");
        let first = a.address();
        assert_ne!(first, b.address());
        assert!(first.is_multiple_of(PAGE));
        assert_eq!(self.used, before + 2 * PAGE);
        // Write only within the owned frame, outside the free-list link.
        let sentinel = (first + self.offset + 8) as *mut u64;
        unsafe { sentinel.write_volatile(0x55aa) };
        self.release(a);
        let c = self.take().expect("Frame reuse failed");
        assert_eq!(first, c.address());
        // Recycled metadata must be cleared before use.
        assert_eq!(unsafe { ((first + self.offset) as *const u64).read() }, 0);
        // Reacquiring the same frame permits reading its previous sentinel.
        assert_eq!(unsafe { sentinel.read_volatile() }, 0);
        self.release(c);
        self.release(b);
        assert_eq!(self.used, before);
        for kind in 1..=7 {
            assert!(Entry {
                base: PAGE,
                length: PAGE,
                kind
            }
            .pages()
            .is_empty());
        }
        assert!(Entry {
            base: PAGE + 1,
            length: PAGE,
            kind: 0
        }
        .pages()
        .is_empty());
        crate::serial::send("FRAMES OK\n");
    }
}
