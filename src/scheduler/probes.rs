use super::{interrupts_enabled, paging, serial, timer, Scheduler, State, Thread};
use core::{
    arch::{asm, global_asm},
    ffi::c_void,
};

global_asm!(include_str!("probe.S"));
extern "C" {
    fn biz_probe_swap(other: *mut usize, thread: *const c_void, seed: u64) -> u64;
}
const ROUNDS: u64 = 64;
fn worker(thread: &Thread) {
    let mut local = [0u64; 32];
    let addr = local.as_ptr() as usize;
    assert!(
        addr >= thread.top - paging::STACK_BYTES
            && addr + core::mem::size_of_val(&local) <= thread.top
    );
    for round in 0..ROUNDS {
        let seed = (thread.tid << 32) | round;
        local.fill(seed);
        core::hint::black_box(&mut local);
        thread.state.set(State::Ready);
        // Same stack exchange as suspend, with a callee-saved register probe.
        let ok = unsafe {
            biz_probe_swap(
                thread.other.as_ptr(),
                core::ptr::from_ref(thread).cast(),
                seed,
            )
        };
        assert_eq!(ok, 1);
        assert!(interrupts_enabled());
        assert_eq!(thread.state.get(), State::Running);
        assert_eq!(thread.dispatches.get(), round + 2);
        assert!(core::hint::black_box(&local).iter().all(|&v| v == seed));
    }
}
fn sleeper(thread: &Thread) {
    assert!(interrupts_enabled());
    thread.yield_now();
    assert_eq!(thread.dispatches.get(), 2);
    let start = timer::ticks();
    // A real IRQ0 must return to this worker stack before it yields.
    while timer::ticks() == start {
        unsafe { asm!("hlt", options(nostack, nomem)) }
    }
    let now = timer::ticks();
    thread.sleep(3);
    assert!(timer::ticks() >= now + 3);
}

pub(super) fn run(s: &mut Scheduler) {
    let before = crate::heap::used();
    let ids: [u64; paging::STACK_COUNT] =
        core::array::from_fn(|_| s.spawn("probe", worker).unwrap());
    assert!(s.spawn("overflow", worker).is_none());
    // IRQs are on at entry. Exercise refusal to switch from a critical section.
    unsafe { asm!("cli") }
    let blocked = s.run_one();
    unsafe { asm!("sti") }
    assert!(blocked.is_none());
    for _ in 0..=ROUNDS {
        for id in ids {
            assert_eq!(s.run_one(), Some(id))
        }
    }
    assert!(s.slots.iter().all(Option::is_none));
    serial::send("SCHED ROUNDROBIN 4x64 OK\nSCHED REGISTERS STACK OK\n");
    let fresh = s.spawn("sleep", sleeper).unwrap();
    assert!(fresh > ids[ids.len() - 1]);
    assert_eq!(s.run_one(), Some(fresh));
    assert_eq!(s.run_one(), Some(fresh));
    let start = timer::ticks();
    while s.run_one().is_none() {
        assert!(timer::ticks() - start < 100, "worker failed to wake");
        // Permit IRQ0 to advance the wake deadline.
        unsafe { asm!("hlt", options(nostack, nomem)) }
    }
    assert!(s.slots.iter().all(Option::is_none));
    assert_eq!(crate::heap::used(), before);
    serial::send("SCHED IRQ WAKE OK\nSCHED EXIT REUSE OK\n");
}
