use crate::memory::{Frames, PAGE};
use core::arch::asm;

const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
const NX: u64 = 1 << 63;
const PRESENT_RW: u64 = 3;
const SLOT: usize = 384;
// Last leaf is outside every guarded stack. Only virtual xAPIC CPUs use it.
pub const LAPIC: usize = START as usize + (PAGES / 512 * 512 + 511) * 4096;
const START: u64 = 0xffff_c000_0000_0000;
pub const HEAP: usize = (START + PAGE) as usize;
pub const PAGES: usize = 4096;
pub const STACK_COUNT: usize = 4;
pub const PROCESS_STACKS: usize = 3;
const TOTAL_STACKS: usize = STACK_COUNT + PROCESS_STACKS;
const STACK_PAGES: usize = 8;
pub const STACK_BYTES: usize = STACK_PAGES * PAGE as usize;
// The last leaf table starts with a heap page and an unmapped guard.
const STACK_BASE: usize = PAGES % 512 + 2;
const _: () = assert!(STACK_BASE + TOTAL_STACKS * (STACK_PAGES + 1) <= 511);
pub fn stack_top(slot: usize) -> usize {
    assert!(slot < TOTAL_STACKS);
    START as usize + (PAGES + 2 + slot * (STACK_PAGES + 1) + STACK_PAGES) * PAGE as usize
}

// Only construct a new branch. Existing Limine mappings are never replaced.
pub fn map_heap(frames: &mut Frames) {
    let (root, cr4, mut cr0): (u64, u64, u64);
    let efer: u32;
    // Read the active address space and CPU protection capabilities at CPL0.
    unsafe {
        asm!("mov {}, cr3", out(reg) root);
        asm!("mov {}, cr4", out(reg) cr4);
        asm!("mov {}, cr0", out(reg) cr0);
        asm!("rdmsr", in("ecx") 0xc000_0080u32, out("eax") efer, out("edx") _);
    }
    assert_eq!(cr4 & (1 << 12), 0, "Only four-level paging is supported");
    assert_ne!(efer & (1 << 11), 0, "NX disabled");
    let offset = frames.offset;
    let table = |physical: u64| (offset + physical) as *mut u64;
    let slot = table(root & ADDRESS).wrapping_add(SLOT);
    // The boot CPU alone owns CR3; Limine tables are in the direct map.
    assert_eq!(unsafe { slot.read_volatile() }, 0, "Heap slot occupied");
    let mut fresh = || frames.take().expect("Not enough heap frames").address();
    let pdpt = fresh();
    let pd = fresh();
    let mut pt = fresh();
    // All child tables are zeroed and still private. Leave a guard on each side.
    unsafe {
        table(pdpt).write(pd | PRESENT_RW);
        table(pd).write(pt | PRESENT_RW);
        assert_eq!(table(pt).read_volatile(), 0);
        for i in 1..=PAGES {
            if i % 512 == 0 {
                pt = fresh();
                table(pd).add(i / 512).write(pt | PRESENT_RW);
            }
            table(pt).add(i % 512).write(fresh() | PRESENT_RW | NX);
        }
        assert_eq!(table(pt).add(STACK_BASE - 1).read_volatile(), 0);
        for slot in 0..TOTAL_STACKS {
            let first = STACK_BASE + slot * (STACK_PAGES + 1);
            assert_eq!(table(pt).add(first - 1).read_volatile(), 0);
            for i in first..first + STACK_PAGES {
                table(pt).add(i).write(fresh() | PRESENT_RW | NX);
            }
            assert_eq!(table(pt).add(first + STACK_PAGES).read_volatile(), 0);
        }
        // PCD + PWT: uncached xAPIC MMIO on the emulated PC, supervisor only.
        // This mapping is never dereferenced unless the AP confirms its APIC base.
        table(pt)
            .add(511)
            .write(0xfee0_0000 | PRESENT_RW | NX | 0x18);
        // Enforce supervisor write protection, then publish supervisor-only NX pages.
        cr0 |= 1 << 16;
        asm!("mov cr0, {}", in(reg) cr0);
        slot.write_volatile(pdpt | PRESENT_RW | NX);
        for i in 0..PAGES {
            let addr = HEAP + i * PAGE as usize;
            asm!("invlpg [{}]", in(reg) addr);
            let page = addr as *mut u64;
            page.write_volatile(i as u64 + 1);
        }
        // Detect aliases by checking all sentinels after the last write.
        for i in 0..PAGES {
            let page = (HEAP + i * PAGE as usize) as *mut u64;
            assert_eq!(page.read_volatile(), i as u64 + 1);
            page.write_volatile(0);
        }
    }
    crate::serial::send("PAGING OK\n");
}
