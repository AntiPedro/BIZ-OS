//! Limine MP boot workers. Only the BSP touches the scheduler and allocator.
use core::fmt::Write;
use core::sync::atomic::{AtomicUsize, Ordering};
#[used]
#[link_section = ".requests"]
static mut MP: [u64; 7] = [
    0xc7b1dd30df4c8b88,
    0x0a82e883a194f07b,
    0x95a67b819a1b857e,
    0xa0b61b723b6a73e0,
    0,
    0,
    0,
];

#[repr(C)]
struct Cpu {
    processor: u32,
    lapic: u32,
    reserved: u64,
    entry: AtomicUsize,
    argument: u64,
}
#[repr(C)]
struct Reply {
    revision: u64,
    flags: u32,
    bsp: u32,
    count: usize,
    cpus: *const *mut Cpu,
}
static SIZE: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicUsize = AtomicUsize::new(0);
static WORKERS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn worker(cpu: *const Cpu) -> ! {
    // Limine passes this CPU's stable boot record after observing entry.
    let lane = unsafe { (*cpu).argument } as usize;
    crate::graphics::font::prepare(lane, WORKERS.load(Ordering::Acquire) + 1);
    let packed = SIZE.load(Ordering::Acquire);
    crate::desktop::theme::prepare_photo(
        lane,
        WORKERS.load(Ordering::Acquire) + 1,
        packed >> 32,
        packed & 0xffff_ffff,
    );
    DONE.fetch_add(1, Ordering::Release);
    crate::desktop::theme::photo_jobs(packed >> 32, packed & 0xffff_ffff);
    crate::system::halt()
}

pub fn start((width, height): (usize, usize)) {
    SIZE.store((width << 32) | height, Ordering::Release);
    let mut aps = [core::ptr::null_mut::<Cpu>(); 7];
    let mut n = 0;
    // Bootloader records remain reserved. No AP shares BSP state other
    // than the atomic cache and completion counters.
    unsafe {
        let addr = core::ptr::addr_of!(MP[5]).read_volatile() as *const Reply;
        if let Some(reply) = addr.as_ref() {
            if !reply.cpus.is_null() {
                for i in 0..reply.count.min(256) {
                    let cpu = reply.cpus.add(i).read();
                    if !cpu.is_null() && (*cpu).lapic != reply.bsp && n < aps.len() {
                        aps[n] = cpu;
                        n += 1;
                    }
                }
            }
        }
        WORKERS.store(n, Ordering::Release);
        for (i, &cpu) in aps[..n].iter().enumerate() {
            (*cpu).argument = (i + 1) as u64;
            (*cpu)
                .entry
                .store(worker as *const () as usize, Ordering::Release);
        }
    }
    crate::graphics::font::prepare(0, n + 1);
    crate::desktop::theme::prepare_photo(0, n + 1, width, height);
}
pub fn report() {
    let _ = writeln!(
        crate::serial::Log,
        "SMP FONT workers={} completed={}",
        WORKERS.load(Ordering::Acquire),
        DONE.load(Ordering::Acquire)
    );
}
