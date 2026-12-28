//! Cooperative, single-CPU Ring 0 threads. The boot stack is the dispatcher.
//! Only explicit call boundaries switch stacks. IRQ0 only advances the PIT.
use crate::{paging, serial, timer};
use alloc::rc::Rc;
use core::{
    arch::{asm, global_asm},
    cell::Cell,
    ffi::c_void,
    fmt::Write,
    sync::atomic::{AtomicBool, Ordering},
};

global_asm!(include_str!("switch.S"));
#[cfg(feature = "scheduler-tests")]
mod probes;

extern "C" {
    fn biz_switch(other: *mut usize, thread: *const c_void);
    fn biz_first_entry();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ready,
    Running,
    Sleeping(u64),
    Exited,
}

struct Thread {
    tid: u64,
    name: &'static str,
    entry: fn(&Thread),
    other: Cell<usize>,
    state: Cell<State>,
    dispatches: Cell<u64>,
    top: usize,
}

fn interrupts_enabled() -> bool {
    let flags: usize;
    // Balanced push/pop on the current kernel stack, no change to IF.
    unsafe { asm!("pushfq","pop {}",out(reg) flags,options(preserves_flags)) }
    flags & 0x200 != 0
}

impl Thread {
    fn transfer(&self) {
        // The sole CPU owns both stacks. The assembly touches only the
        // Cell and saves the caller's stack before restoring its peer.
        unsafe { biz_switch(self.other.as_ptr(), core::ptr::from_ref(self).cast()) }
    }
    fn suspend(&self, state: State) {
        assert_eq!(self.state.get(), State::Running);
        assert!(interrupts_enabled(), "yield inside critical section");
        self.state.set(state);
        self.transfer();
        assert_eq!(self.state.get(), State::Running);
    }
    fn yield_now(&self) {
        self.suspend(State::Ready)
    }
    fn sleep(&self, ticks: u64) {
        self.suspend(State::Sleeping(timer::ticks().saturating_add(ticks)))
    }
    fn check_stack(&self) {
        let low = self.top - paging::STACK_BYTES;
        let sp = self.other.get();
        assert!(
            sp >= low + 64 && sp <= self.top - 64 && sp.is_multiple_of(8),
            "invalid saved RSP"
        );
        // Only the dispatcher checks a stack while its owner is suspended.
        assert_eq!(unsafe { (low as *const usize).read_volatile() }, CANARY);
    }
}

const CANARY: usize = 0x4249_5a53_5441_434b;
#[no_mangle]
extern "C" fn biz_thread_entry(thread: &Thread) -> ! {
    (thread.entry)(thread);
    thread.suspend(State::Exited);
    panic!("resumed exited thread")
}

pub struct Scheduler {
    slots: [Option<Rc<Thread>>; paging::STACK_COUNT],
    cursor: usize,
    next: u64,
}
impl Scheduler {
    pub fn new() -> Self {
        static OWNED: AtomicBool = AtomicBool::new(false);
        assert!(!OWNED.swap(true, Ordering::Relaxed), "duplicate stack pool");
        Self {
            slots: core::array::from_fn(|_| None),
            cursor: 0,
            next: 1,
        }
    }
    fn spawn(&mut self, name: &'static str, entry: fn(&Thread)) -> Option<u64> {
        let slot = self.slots.iter().position(Option::is_none)?;
        let tid = self.next;
        self.next = self.next.checked_add(1)?;
        let top = paging::stack_top(slot);
        let low = top - paging::STACK_BYTES;
        let sp = top - 8 * core::mem::size_of::<usize>();
        // map_heap reserved this unused NX slot with an unmapped page on
        // either side. Seed r15..rbp with zero, then flags and the first RET.
        unsafe {
            (low as *mut u8).write_bytes(0, paging::STACK_BYTES);
            (low as *mut usize).write(CANARY);
            let frame = sp as *mut usize;
            frame.add(6).write(0x202);
            frame.add(7).write(biz_first_entry as *const () as usize);
        }
        // Rc keeps the descriptor address stable across dispatcher moves.
        self.slots[slot] = Some(Rc::new(Thread {
            tid,
            name,
            entry,
            other: Cell::new(sp),
            state: Cell::new(State::Ready),
            dispatches: Cell::new(0),
            top,
        }));
        Some(tid)
    }
    pub fn run_one(&mut self) -> Option<u64> {
        if !interrupts_enabled() {
            return None;
        }
        let now = timer::ticks();
        for _ in 0..self.slots.len() {
            let i = self.cursor;
            self.cursor = (i + 1) % self.slots.len();
            let Some(thread) = self.slots[i].as_deref() else {
                continue;
            };
            match thread.state.get() {
                State::Ready => {}
                State::Sleeping(until) if now >= until => {}
                _ => continue,
            }
            let tid = thread.tid;
            thread.check_stack();
            thread.state.set(State::Running);
            thread
                .dispatches
                .set(thread.dispatches.get().saturating_add(1));
            thread.transfer();
            thread.check_stack();
            assert!(interrupts_enabled());
            if thread.state.get() == State::Exited {
                // Drop the descriptor only after returning to the boot stack.
                self.slots[i] = None;
            }
            return Some(tid);
        }
        None
    }
    pub fn start(&mut self) {
        #[cfg(feature = "scheduler-tests")]
        probes::run(self);
        let id = self.spawn("rtc", clock_worker).expect("RTC stack");
        assert_eq!(self.run_one(), Some(id));
        serial::send("SCHEDULER READY\n");
    }
    pub fn report(&self, out: &mut impl Write) {
        let _ = writeln!(out, "TID  Kernel thread  State  Stack  Dispatches");
        for t in self.slots.iter().flatten() {
            let _ = writeln!(
                out,
                "{}  {}  {:?}  {} KiB  {}",
                t.tid,
                t.name,
                t.state.get(),
                paging::STACK_BYTES / 1024,
                t.dispatches.get()
            );
        }
    }
}

use core::sync::atomic::AtomicU32;
static RTC: AtomicU32 = AtomicU32::new(u32::MAX);
fn clock_worker(thread: &Thread) {
    loop {
        // Give the dispatcher a turn before retrying an RTC update race.
        let sample = crate::system::time().or_else(|| {
            thread.yield_now();
            crate::system::time()
        });
        let packed = sample.map_or(u32::MAX, |(h, m, s)| u32::from_le_bytes([h, m, s, 0]));
        RTC.store(packed, Ordering::Relaxed);
        thread.sleep(25);
    }
}
pub fn time() -> Option<(u8, u8, u8)> {
    let [h, m, s, invalid] = RTC.load(Ordering::Relaxed).to_le_bytes();
    (invalid == 0).then_some((h, m, s))
}
