//! Bounded, non-preemptive kernel jobs. APs use Limine stacks and their own
//! timer gate. No scheduler or allocator pointers cross processor boundaries.
use crate::paging::LAPIC;
use core::{
    arch::{asm, global_asm},
    fmt::Write,
    sync::atomic::{AtomicU8, AtomicUsize, Ordering::*},
};
const BLOCK: usize = 4096;
const FREE: u8 = 0;
const READY: u8 = 1;
const BUSY: u8 = 2;
const COMPLETE: u8 = 3;
const ABANDONED: u8 = 4;
struct Work {
    state: AtomicU8,
    bytes: [AtomicU8; BLOCK],
    len: AtomicUsize,
    result: AtomicUsize,
    cpu: AtomicUsize,
}
static SLOTS: [Work; 8] = [const {
    Work {
        state: AtomicU8::new(FREE),
        bytes: [const { AtomicU8::new(0) }; BLOCK],
        len: AtomicUsize::new(0),
        result: AtomicUsize::new(0),
        cpu: AtomicUsize::new(0),
    }
}; 8];
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static COUNTS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
#[repr(C, packed)]
struct Idtr {
    limit: u16,
    base: usize,
}
global_asm!(
    ".section .text",
    ".global biz_ap_tick",
    "biz_ap_tick:",
    "iretq"
);
extern "C" {
    fn biz_ap_tick();
    fn biz_ap_stop();
}
global_asm!(
    ".section .text",
    ".global biz_ap_stop",
    "biz_ap_stop:",
    "cli",
    "2:",
    "hlt",
    "jmp 2b"
);
static mut GATES: [[u128; 256]; 8] = [[0; 256]; 8];
pub(super) fn enable(lane: usize) -> bool {
    // Only use the standard xAPIC in a hypervisor, never change its MSR mode.
    let features = core::arch::x86_64::__cpuid(1);
    if features.ecx & (1 << 31) == 0 || features.edx & (1 << 9) == 0 {
        return false;
    }
    let low: u32;
    let high: u32;
    const CS: u128 = 8;
    // SAFETY: CPL0 on an AP, interrupts masked, each lane owns its IDT forever.
    // Mask local legacy pins before enabling the private timer.
    // Global PIC routing and the BSP's timer remain unchanged.
    unsafe {
        asm!("rdmsr",in("ecx")27u32,out("eax")low,out("edx")high);
        if high != 0 || low & 0xffff_fc00 != 0xfee0_0800 {
            return false;
        }
        crate::interrupts::ap_segments();
        let base = core::ptr::addr_of_mut!(GATES)
            .cast::<u128>()
            .add(lane * 256);
        let descriptor =
            |addr: u128| (addr & 65535) | (CS << 16) | (0x8eu128 << 40) | ((addr & !65535) << 32);
        // Unexpected exceptions park only this worker. The BSP owns timeouts.
        let stop = descriptor(biz_ap_stop as *const () as usize as u128);
        for vector in 0..256 {
            base.add(vector).write(stop);
        }
        let gate = descriptor(biz_ap_tick as *const () as usize as u128);
        base.add(0xf0).write(gate);
        base.add(0xff).write(gate);
        let idtr = Idtr {
            limit: 4095,
            base: base as usize,
        };
        asm!("lidt [{}]",in(reg)&idtr,options(nostack));
        let reg = |offset: usize| (LAPIC + offset) as *mut u32;
        reg(0x350).write_volatile(1 << 16);
        reg(0x360).write_volatile(1 << 16);
        reg(0x80).write_volatile(0);
        reg(0xf0).write_volatile(0x1ff);
        reg(0x3e0).write_volatile(3);
        reg(0x320).write_volatile(0x200f0);
        reg(0x380).write_volatile(1_000_000);
    }
    ACTIVE.fetch_add(1, Release);
    true
}
fn summary(data: impl Iterator<Item = u8>) -> usize {
    data.fold(0, |s, b| {
        s + usize::from(b == 10) + (usize::from(b == 0) << 32)
    })
}
pub(super) fn dispatch(lane: usize) -> ! {
    loop {
        for n in 0..SLOTS.len() {
            let job = &SLOTS[(lane + n) % SLOTS.len()];
            if job
                .state
                .compare_exchange(READY, BUSY, Acquire, Relaxed)
                .is_err()
            {
                continue;
            }
            let value = summary(
                job.bytes[..job.len.load(Relaxed)]
                    .iter()
                    .map(|v| v.load(Relaxed)),
            );
            job.result.store(value, Relaxed);
            job.cpu.store(lane, Relaxed);
            COUNTS[lane].fetch_add(1, Relaxed);
            if job
                .state
                .compare_exchange(BUSY, COMPLETE, Release, Relaxed)
                .is_err()
            {
                job.state.store(FREE, Release);
            }
        }
        // SAFETY: this CPU has a private timer gate. STI's shadow covers HLT.
        // Service the local timer only, then acknowledge before the next sleep.
        unsafe {
            asm!("sti", "hlt", "cli");
            ((LAPIC + 0xb0) as *mut u32).write_volatile(0);
        }
    }
}
fn collect(job: &Work, data: &[u8], until: u64) -> (usize, usize) {
    let mut spins = 0usize;
    loop {
        spins = spins.saturating_add(1);
        match job.state.load(Acquire) {
            COMPLETE => {
                let pair = (job.result.load(Relaxed), job.cpu.load(Relaxed));
                job.state.store(FREE, Release);
                return pair;
            }
            state
                if spins >= 4_000_000
                    || crate::timer::ticks().wrapping_sub(until) < (1u64 << 63) =>
            {
                let next = if state == BUSY { ABANDONED } else { FREE };
                if job
                    .state
                    .compare_exchange(state, next, AcqRel, Acquire)
                    .is_ok()
                {
                    return (summary(data.iter().copied()), 0);
                }
            }
            _ => core::hint::spin_loop(),
        }
    }
}
// Single BSP producer, at most one batch in flight. A timed-out consumer
// owns its private copy until it publishes FREE. No borrowed data escapes.
pub fn analyze(data: &[u8]) -> (usize, usize, usize) {
    let mut total = 0usize;
    let mut remote = 0;
    for batch in data.chunks(BLOCK * SLOTS.len()) {
        let mut sent = 0u8;
        if ACTIVE.load(Acquire) > 0 {
            for (i, chunk) in batch.chunks(BLOCK).enumerate() {
                let job = &SLOTS[i];
                if job.state.load(Acquire) != FREE {
                    continue;
                }
                for (a, b) in job.bytes.iter().zip(chunk) {
                    a.store(*b, Relaxed);
                }
                job.len.store(chunk.len(), Relaxed);
                sent |= 1 << i;
                job.state.store(READY, Release);
            }
        }
        let until = crate::timer::ticks().wrapping_add(20);
        for (i, chunk) in batch.chunks(BLOCK).enumerate() {
            if sent & (1 << i) != 0 {
                let (value, cpu) = collect(&SLOTS[i], chunk, until);
                total += value;
                remote += usize::from(cpu != 0);
            } else {
                total += summary(chunk.iter().copied());
            }
        }
    }
    (total & 0xffff_ffff, total >> 32, remote)
}
pub(super) fn report(out: &mut impl Write) {
    let _ = writeln!(out, "AP runtime workers={}", ACTIVE.load(Acquire));
    for (i, c) in COUNTS.iter().enumerate().skip(1) {
        let n = c.load(Relaxed);
        if n > 0 {
            let _ = writeln!(out, "CPU {i} runtime blocks={n}");
        }
    }
}
pub(super) fn probe() {
    if ACTIVE.load(Acquire) > 0 && analyze(b"a\nb\0") == (1, 1, 1) && analyze(b"b\n\n") == (2, 0, 1)
    {
        crate::serial::send("AP DISPATCH OK\n");
    }
}
