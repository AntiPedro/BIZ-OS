use crate::paging::{HEAP, PAGES};
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU64, Ordering};

// One atomic bitmap covers the entire 64 KiB arena. No metadata in user blocks.
const SIZE: usize = PAGES * 4096;
const UNIT: usize = SIZE / 64;

struct Arena(AtomicU64);
#[global_allocator]
static ARENA: Arena = Arena(AtomicU64::new(u64::MAX));

fn mask(layout: Layout) -> Option<u64> {
    if layout.size() == 0 || layout.size() > SIZE || layout.align() > 4096 {
        return None;
    }
    Some(u64::MAX >> (64 - layout.size().div_ceil(UNIT)))
}

// SAFETY: all returned runs are disjoint, correctly aligned and backed by
// permanent supervisor pages. Before map_heap, the bitmap refuses all requests.
unsafe impl GlobalAlloc for Arena {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(bits) = mask(layout) else {
            return null_mut();
        };
        let stride = layout.align().div_ceil(UNIT);
        for start in (0..=bits.leading_zeros() as usize).step_by(stride) {
            let run = bits << start;
            let mut old = self.0.load(Ordering::Acquire);
            while old & run == 0 {
                match self.0.compare_exchange_weak(
                    old,
                    old | run,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => return (HEAP + start * UNIT) as *mut u8,
                    Err(actual) => old = actual,
                }
            }
        }
        null_mut()
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // GlobalAlloc requires the original pointer and matching layout.
        if let Some(bits) = mask(layout) {
            let delta = (ptr as usize).wrapping_sub(HEAP);
            if delta <= SIZE - layout.size() && delta.is_multiple_of(UNIT) {
                self.0
                    .fetch_and(!(bits << (delta / UNIT)), Ordering::Release);
            }
        }
    }
}

pub fn used() -> usize {
    ARENA.0.load(Ordering::Acquire).count_ones() as usize * UNIT
}

/// # Safety
/// Called once immediately after installing all heap mappings.
pub unsafe fn start() {
    ARENA.0.store(0, Ordering::Release);
    let page = Layout::from_size_align(4096, 4096).unwrap();
    let full = Layout::from_size_align(SIZE, 4096).unwrap();
    // Exercise bounds without dereferencing invalid addresses or freeing twice.
    unsafe {
        let p = ARENA.alloc(page);
        assert_eq!(p as usize, HEAP);
        assert!(ARENA.alloc(full).is_null());
        ARENA.dealloc(p, page);
        let all = ARENA.alloc(full);
        assert_eq!(all as usize, HEAP);
        assert!(ARENA.alloc(page).is_null());
        all.add(SIZE - 1).write_volatile(0xa5);
        assert_eq!(all.add(SIZE - 1).read_volatile(), 0xa5);
        ARENA.dealloc(all, full);
    }
    for _ in 0..128 {
        let bytes = alloc::vec![0xabu8; 2049];
        assert_eq!(core::hint::black_box(&bytes)[2048], 0xab);
    }
    assert_eq!(used(), 0, "Heap leak");
    crate::serial::send("HEAP OK\n");
}
