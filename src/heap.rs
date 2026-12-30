use crate::paging::{HEAP, PAGES};
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU64, Ordering};

// Small runs share a bitmap. Larger runs claim consecutive whole banks.
use core::sync::atomic::AtomicUsize;
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
pub const CAPACITY: usize = PAGES * 4096;
pub fn active() -> usize {
    ACTIVE.load(Ordering::Acquire) * SIZE
}
const SIZE: usize = 65536;
const BANKS: usize = PAGES * 4096 / SIZE;
const UNIT: usize = SIZE / 64;

struct Arena([AtomicU64; BANKS]);
#[global_allocator]
static ARENA: Arena = Arena([const { AtomicU64::new(u64::MAX) }; BANKS]);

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
        if layout.size() > CAPACITY || layout.align() > 4096 || layout.size() == 0 {
            return null_mut();
        }
        loop {
            let limit = ACTIVE.load(Ordering::Acquire);
            if limit == 0 {
                return null_mut();
            }
            if layout.size() > SIZE {
                let count = layout.size().div_ceil(SIZE);
                let mut start = 0;
                while start + count <= limit {
                    let mut end = start;
                    while end < start + count
                        && self.0[end]
                            .compare_exchange(0, u64::MAX, Ordering::AcqRel, Ordering::Acquire)
                            .is_ok()
                    {
                        end += 1;
                    }
                    if end == start + count {
                        return (HEAP + start * SIZE) as *mut u8;
                    }
                    // Only release banks this attempt acquired. No blocking on preemption.
                    for bank in &self.0[start..end] {
                        bank.store(0, Ordering::Release);
                    }
                    start = end + 1;
                }
            } else {
                let Some(bits) = mask(layout) else {
                    return null_mut();
                };
                let stride = layout.align().div_ceil(UNIT);
                for (index, bank) in self.0[..limit].iter().enumerate() {
                    if bank.load(Ordering::Relaxed) == u64::MAX {
                        continue;
                    }
                    for start in (0..=bits.leading_zeros() as usize).step_by(stride) {
                        let run = bits << start;
                        let mut old = bank.load(Ordering::Acquire);
                        while old & run == 0 {
                            match bank.compare_exchange_weak(
                                old,
                                old | run,
                                Ordering::AcqRel,
                                Ordering::Acquire,
                            ) {
                                Ok(_) => return (HEAP + index * SIZE + start * UNIT) as *mut u8,
                                Err(actual) => old = actual,
                            }
                        }
                    }
                }
            }
            if limit == BANKS {
                return null_mut();
            }
            ACTIVE.fetch_max((limit * 2).min(BANKS), Ordering::AcqRel);
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // GlobalAlloc requires the original pointer and matching layout.
        if layout.size() > SIZE {
            let first = (ptr as usize - HEAP) / SIZE;
            for bank in &self.0[first..first + layout.size().div_ceil(SIZE)] {
                bank.store(0, Ordering::Release);
            }
        } else if let Some(bits) = mask(layout) {
            let delta = (ptr as usize).wrapping_sub(HEAP);
            if delta < SIZE * BANKS && delta.is_multiple_of(UNIT) {
                let bank = &self.0[delta / SIZE];
                let delta = delta % SIZE;
                bank.fetch_and(!(bits << (delta / UNIT)), Ordering::Release);
            }
        }
    }
}

pub fn used() -> usize {
    ARENA
        .0
        .iter()
        .map(|bank| bank.load(Ordering::Acquire).count_ones() as usize * UNIT)
        .sum()
}

/// # Safety
/// Called once immediately after installing all heap mappings.
pub unsafe fn start() {
    for bank in &ARENA.0 {
        bank.store(0, Ordering::Release);
    }
    ACTIVE.store(16, Ordering::Release);
    let page = Layout::from_size_align(4096, 4096).unwrap();
    let full = Layout::from_size_align(SIZE, 4096).unwrap();
    // Exercise bounds without dereferencing invalid addresses or freeing twice.
    unsafe {
        let p = ARENA.alloc(page);
        assert_eq!(p as usize, HEAP);
        let second = ARENA.alloc(full);
        assert_eq!(second as usize, HEAP + SIZE);
        ARENA.dealloc(second, full);
        ARENA.dealloc(p, page);
        let all = ARENA.alloc(full);
        assert_eq!(all as usize, HEAP);
        let next = ARENA.alloc(page);
        assert_eq!(next as usize, HEAP + SIZE);
        ARENA.dealloc(next, page);
        all.add(SIZE - 1).write_volatile(0xa5);
        assert_eq!(all.add(SIZE - 1).read_volatile(), 0xa5);
        ARENA.dealloc(all, full);
    }
    for _ in 0..128 {
        let bytes = alloc::vec![0xabu8; 2049];
        assert_eq!(core::hint::black_box(&bytes)[2048], 0xab);
    }
    {
        let mut data = alloc::vec![0u8;2*1024*1024+1];
        for (i, v) in data.iter_mut().step_by(4096).enumerate() {
            *v = (i % 251) as u8;
        }
        assert_eq!(
            core::hint::black_box(&data)[2 * 1024 * 1024],
            (512 % 251) as u8
        );
        assert!(active() >= data.len());
    }
    assert_eq!(used(), 0, "Heap leak");
    ACTIVE.store(16, Ordering::Release);
    crate::serial::send("HEAP MULTIBANK OK\n");
    crate::serial::send("HEAP OK\n");
}
