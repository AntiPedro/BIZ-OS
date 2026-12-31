//! Cooperative kernel work queues on Limine CPUs. Ring 3 and IRQ0 stay on the BSP.
mod queues;
mod runtime;
use core::fmt::Write;
use core::sync::atomic::{AtomicUsize, Ordering};
pub use runtime::analyze;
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
static ROOT: AtomicUsize = AtomicUsize::new(0);
static SIZE: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicUsize = AtomicUsize::new(0);
static WORKERS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn worker(cpu: *const Cpu) -> ! {
    // Limine passes this CPU's stable boot record after observing entry.
    let lane = unsafe { (*cpu).argument } as usize;
    let packed = SIZE.load(Ordering::Acquire);
    let count = WORKERS.load(Ordering::Acquire) + 1;
    queues::run(lane, count, packed >> 32, packed & 0xffff_ffff);
    // Do not touch the local controller if this AP has a different boot root.
    let live =
        crate::user::root() as usize == ROOT.load(Ordering::Acquire) && runtime::enable(lane);
    DONE.fetch_add(1, Ordering::Release);
    if live {
        runtime::dispatch(lane);
    }
    crate::system::halt()
}

pub fn start((width, height): (usize, usize)) {
    ROOT.store(crate::user::root() as usize, Ordering::Release);
    SIZE.store((width << 32) | height, Ordering::Release);
    let mut aps = [core::ptr::null_mut::<Cpu>(); 7];
    let mut n = 0;
    // Bootloader records remain reserved. APs share only atomic work data and immutable tables.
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
        queues::init(n + 1);
        WORKERS.store(n, Ordering::Release);
        for (i, &cpu) in aps[..n].iter().enumerate() {
            (*cpu).argument = (i + 1) as u64;
            (*cpu)
                .entry
                .store(worker as *const () as usize, Ordering::Release);
        }
    }
    queues::run(0, n + 1, width, height);
}
pub fn online_at_boot() -> usize {
    DONE.load(Ordering::Acquire) + 1
}
pub fn stats(out: &mut impl Write) {
    runtime::report(out);
    queues::report(out, WORKERS.load(Ordering::Acquire) + 1);
}
pub fn report() {
    // Give slow virtual CPUs a bounded opportunity to publish their counters.
    let start = crate::timer::ticks();
    for _ in 0..1_000_000 {
        if DONE.load(Ordering::Acquire) == WORKERS.load(Ordering::Acquire)
            || crate::timer::ticks().wrapping_sub(start) > 100
        {
            break;
        }
        core::hint::spin_loop();
    }
    runtime::probe();
    stats(&mut crate::serial::Log);
    let _ = writeln!(
        crate::serial::Log,
        "SMP FONT workers={} completed={}",
        WORKERS.load(Ordering::Acquire),
        DONE.load(Ordering::Acquire)
    );
}
