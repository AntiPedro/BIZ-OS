//! Single-CPU kernel jobs. PID 1 includes the foreground cooperative scheduler.
use crate::{paging, timer};
use core::{
    arch::asm,
    cell::UnsafeCell,
    fmt::Write,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

const N: usize = paging::PROCESS_STACKS + 1;
const COOKIE: usize = 0x425a_5354_4143_4b21;
const FRAME: usize = 20 * 8;
static WORK: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ready,
    Running,
    Sleeping(u64),
    Exited,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Kernel,
    Counter,
    Pulse,
    Once,
}
#[derive(Clone, Copy)]
struct Slot {
    pid: u64,
    kind: Kind,
    state: State,
    sp: usize,
    cuts: u64,
}
const EMPTY: Slot = Slot {
    pid: 0,
    kind: Kind::Kernel,
    state: State::Exited,
    sp: 0,
    cuts: 0,
};
struct Table {
    slots: [Slot; N],
    current: usize,
    next: u64,
}
struct Global(UnsafeCell<Table>);
// SAFETY: only the boot CPU runs. Every access masks IRQs; NMI and fault
// handlers never touch this table. No borrow may survive a stack switch.
unsafe impl Sync for Global {}
static JOBS: Global = Global(UnsafeCell::new(Table {
    slots: {
        let mut s = [EMPTY; N];
        s[0] = Slot {
            pid: 1,
            state: State::Running,
            ..EMPTY
        };
        s
    },
    current: 0,
    next: 2,
}));

fn exclusive<R>(f: impl FnOnce(&mut Table) -> R) -> R {
    let flags: usize;
    // SAFETY: save IF before entering the single-CPU critical section. No
    // callback blocks, enables interrupts, or invokes the scheduler trap.
    unsafe {
        asm!("pushfq","pop {}","cli",out(reg) flags);
        let result = f(&mut *JOBS.0.get());
        if flags & 512 != 0 {
            asm!("sti");
        }
        result
    }
}

fn top(i: usize) -> usize {
    paging::stack_top(paging::STACK_COUNT + i - 1)
}

extern "C" {
    fn job_start();
}

fn spawn(kind: Kind) -> Result<u64, &'static str> {
    exclusive(|t| {
        let i = (1..N)
            .find(|&i| t.slots[i].state == State::Exited)
            .ok_or("No free job slot")?;
        let pid = t.next;
        t.next = pid.checked_add(1).ok_or("PID exhausted")?;
        let end = top(i);
        let low = end - paging::STACK_BYTES;
        let sp = end - FRAME;
        // SAFETY: this inactive, exclusively owned mapped stack cannot be selected
        // until publication. Mirror save_gprs and the five-word IRETQ frame.
        unsafe {
            (low as *mut u8).write_bytes(0, paging::STACK_BYTES);
            (low as *mut usize).write(COOKIE);
            ((sp + 15 * 8) as *mut [usize; 5]).write([
                job_start as *const () as usize,
                8,
                0x202,
                end,
                16,
            ]);
        }
        WORK[i].store(0, Relaxed);
        t.slots[i] = Slot {
            pid,
            kind,
            state: State::Ready,
            sp,
            cuts: 0,
        };
        Ok(pid)
    })
}

fn kill(pid: u64) -> Result<(), &'static str> {
    if pid <= 1 {
        return Err("Protected PID");
    }
    exclusive(|t| {
        // Only suspended, resource-free kernel jobs may be discarded.
        let s = t
            .slots
            .iter_mut()
            .find(|s| s.pid == pid && matches!(s.state, State::Ready | State::Sleeping(_)))
            .ok_or("No such live PID")?;
        s.state = State::Exited;
        Ok(())
    })
}

fn validate(i: usize, sp: usize) {
    if i == 0 {
        return;
    }
    let end = top(i);
    let low = end - paging::STACK_BYTES;
    assert!((low + 8..=end - FRAME).contains(&sp));
    // SAFETY: the bottom word of each permanently mapped worker stack is reserved.
    assert_eq!(unsafe { (low as *const usize).read_volatile() }, COOKIE);
}

// IRQ0 (0) or DPL0 software interrupt (1 sleep, 2 exit). The gate keeps
// IF clear through the assembly stack exchange until IRETQ restores it.
#[no_mangle]
extern "C" fn biz_schedule(sp: usize, reason: usize) -> usize {
    // SAFETY: entered only via the masked gates, outside exclusive().
    let t = unsafe { &mut *JOBS.0.get() };
    let now = timer::ticks();
    let old = t.current;
    validate(old, sp);
    let prev = &mut t.slots[old];
    prev.sp = sp;
    prev.state = match reason {
        1 if old != 0 => State::Sleeping(now.wrapping_add(10)),
        2 if old != 0 => State::Exited,
        _ => State::Ready,
    };
    for step in 1..=N {
        let i = (old + step) % N;
        let s = &mut t.slots[i];
        if matches!(s.state, State::Sleeping(until) if now.wrapping_sub(until) < (1 << 63)) {
            s.state = State::Ready;
        }
        if s.state == State::Ready {
            validate(i, s.sp);
            s.state = State::Running;
            t.current = i;
            if reason == 0 && old != i {
                t.slots[old].cuts = t.slots[old].cuts.saturating_add(1);
            }
            return t.slots[i].sp;
        }
    }
    unreachable!("PID 1 always runnable")
}

#[no_mangle]
extern "C" fn biz_job() -> ! {
    let (i, kind) = exclusive(|t| (t.current, t.slots[t.current].kind));
    let work = &WORK[i];
    match kind {
        Kind::Counter => {
            // SAFETY: fixed atomic cell lives forever. Keep caller-saved registers
            // live across arbitrary IRQ boundaries; a corrupted restore traps in CI.
            unsafe {
                asm!(
                     "mov r10, 0x12345678",
                    "mov r11, 0x23456789",
                    "mov rax, 0x34567890",
                    "2:",
                    "cmp r10, 0x12345678",
                    "jne 3f",
                    "cmp r11, 0x23456789",
                    "jne 3f",
                    "cmp rax, 0x34567890",
                    "jne 3f",
                    "lock inc qword ptr [rdi]",
                    "pause",
                    "jmp 2b",
                    "3:",
                    "ud2",
                    in("rdi") work.as_ptr(),
                    options(noreturn))
            }
        }
        Kind::Pulse => loop {
            work.fetch_add(1, Relaxed);
            // SAFETY: DPL0 trap saves all registers and returns after wakeup.
            unsafe {
                asm!("int 0x81",in("rax") 1usize);
            }
        },
        Kind::Once => {
            work.fetch_add(1, Relaxed);
            // SAFETY: no live resources; the retired stack will not resume.
            unsafe { asm!("int 0x81",in("rax") 2usize,options(noreturn)) }
        }
        Kind::Kernel => unreachable!(),
    }
}

pub fn command(cmd: &str, args: &str, out: &mut impl Write) {
    let arg = args.trim();
    match cmd {
        "ps" => {
            let (slots, work) = exclusive(|t| (t.slots, WORK.each_ref().map(|w| w.load(Relaxed))));
            let _ = writeln!(out, "PID Job State IRQ-switches Work");
            for (i, s) in slots.iter().enumerate() {
                if s.pid != 0 {
                    let _ = writeln!(
                        out,
                        "{} {:?} {:?} {} {}",
                        s.pid, s.kind, s.state, s.cuts, work[i]
                    );
                }
            }
        }
        "run" => {
            let kind = match arg {
                "counter" => Kind::Counter,
                "pulse" => Kind::Pulse,
                "once" => Kind::Once,
                _ => {
                    let _ = writeln!(out, "run counter|pulse|once");
                    return;
                }
            };
            match spawn(kind) {
                Ok(pid) => {
                    let _ = writeln!(out, "Started PID {pid}");
                }
                Err(e) => {
                    let _ = writeln!(out, "{e}");
                }
            }
        }
        _ => match arg.parse().map_err(|_| "kill <pid>").and_then(kill) {
            Ok(()) => {
                let _ = writeln!(out, "Stopped PID {arg}");
            }
            Err(e) => {
                let _ = writeln!(out, "{e}");
            }
        },
    }
}

#[cfg(feature = "scheduler-tests")]
pub fn check() {
    fn wait(mut done: impl FnMut() -> bool) {
        let start = timer::ticks();
        while !done() {
            assert!(timer::ticks().wrapping_sub(start) < 200);
            core::hint::spin_loop();
        }
    }
    let a = spawn(Kind::Counter).unwrap();
    let b = spawn(Kind::Counter).unwrap();
    let c = spawn(Kind::Pulse).unwrap();
    assert!(spawn(Kind::Once).is_err());
    assert!(kill(1).is_err() && kill(0).is_err());
    wait(|| WORK[3].load(Relaxed) >= 2);
    let before = [WORK[1].load(Relaxed), WORK[2].load(Relaxed)];
    assert!(before.iter().all(|&v| v > 0));
    wait(|| WORK[1].load(Relaxed) > before[0] && WORK[2].load(Relaxed) > before[1]);
    assert!(exclusive(
        |t| t.current == 0 && t.slots[..3].iter().all(|s| s.cuts >= 2)
    ));
    crate::serial::send("PREEMPT IRQ OK\n");
    for pid in [a, b, c] {
        kill(pid).unwrap();
    }
    let d = spawn(Kind::Once).unwrap();
    assert!(d > c);
    wait(|| exclusive(|t| t.slots[1].state == State::Exited));
    assert_eq!(WORK[1].load(Relaxed), 1);
    let e = spawn(Kind::Pulse).unwrap();
    assert!(e > d && kill(d).is_err() && kill(a).is_err());
    wait(|| exclusive(|t| matches!(t.slots[1].state, State::Sleeping(_))));
    kill(e).unwrap();
    assert!(kill(e).is_err());
    crate::serial::send("PID LIFECYCLE OK\n");
}
