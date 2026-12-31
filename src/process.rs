//! Single-CPU kernel and user jobs. PID 1 includes the foreground cooperative scheduler.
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
    User,
    Biz,
}
impl Kind {
    fn is_user(self) -> bool {
        matches!(self, Self::User | Self::Biz)
    }
}
#[derive(Clone, Copy)]
struct Slot {
    weight: u8,
    remaining: u8,
    inbox: [u32; 8],
    origins: [u64; 8],
    last_sender: u64,
    restricted: bool,
    grants: [(u64, bool); N],
    pending: usize,
    head: usize,
    limit: usize,
    pid: u64,
    kind: Kind,
    state: State,
    sp: usize,
    cuts: u64,
    samples: u64,
    fault: u64,
    last_call: u64,
    name: [u8; 40],
}
impl Slot {
    fn queue_status(&self) -> u64 {
        ((self.limit as u64) << 32) | self.pending as u64
    }
    fn set_limit(&mut self, limit: u64) -> u64 {
        if !(1..=self.inbox.len() as u64).contains(&limit) {
            return (-22i64) as u64;
        }
        if limit < self.pending as u64 {
            return (-16i64) as u64;
        }
        self.limit = limit as usize;
        0
    }
    // Rights live on the receiver. A reused slot never inherits the old PID.
    fn deliver(&mut self, source: usize, pid: u64, value: u32) -> u64 {
        let (allowed, once) = self.grants[source];
        if self.restricted && pid != self.pid && allowed != pid {
            return (-13i64) as u64;
        }
        let result = self.send(value, pid);
        if result == 0 && once {
            self.grants[source] = (0, false);
        }
        result
    }
    fn send(&mut self, value: u32, pid: u64) -> u64 {
        if self.pending >= self.limit {
            return (-11i64) as u64;
        }
        // Index by physical capacity so resizing never reorders queued words.
        let tail = (self.head + self.pending) % self.inbox.len();
        self.inbox[tail] = value;
        self.origins[tail] = pid;
        self.pending += 1;
        0
    }
    fn receive(&mut self) -> u64 {
        if self.pending == 0 {
            return (-11i64) as u64;
        }
        let value = self.inbox[self.head];
        self.last_sender = self.origins[self.head];
        self.head = (self.head + 1) % self.inbox.len();
        self.pending -= 1;
        u64::from(value)
    }
}
const EMPTY: Slot = Slot {
    weight: 1,
    remaining: 0,
    inbox: [0; 8],
    origins: [0; 8],
    last_sender: 0,
    restricted: false,
    grants: [(0, false); N],
    pending: 0,
    head: 0,
    limit: 8,
    pid: 0,
    kind: Kind::Kernel,
    state: State::Exited,
    sp: 0,
    cuts: 0,
    samples: 0,
    fault: 0,
    last_call: 0,
    name: [0; 40],
};
struct Table {
    kernel: u64,
    spaces: [crate::user::Space; N],
    slots: [Slot; N],
    current: usize,
    next: u64,
}
struct Global(UnsafeCell<Table>);
// SAFETY: only the boot CPU accesses this process table. Every access masks IRQs; NMI and fatal
// kernel handlers never touch this table. No borrow may survive a stack switch.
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
    kernel: 0,
    spaces: [crate::user::Space::EMPTY; N],
    current: 0,
    next: 2,
}));

pub fn init(frames: &mut crate::memory::Frames) {
    exclusive(|t| {
        t.kernel = crate::user::root();
        let zero = frames.take().expect("shared zero frame").address();
        for space in &mut t.spaces[1..] {
            *space = crate::user::Space::reserve(frames, t.kernel, zero);
        }
    });
}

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
    launch(kind, 0, None, "")
}
pub fn start_app(image: &crate::biz::Image<'_>, name: &str) -> Result<u64, &'static str> {
    launch(Kind::Biz, 0, Some(image), name)
}
fn launch(
    kind: Kind,
    mode: usize,
    image: Option<&crate::biz::Image<'_>>,
    title: &str,
) -> Result<u64, &'static str> {
    let mut name = [0; 40];
    name.get_mut(..title.len())
        .ok_or("Name too long")?
        .copy_from_slice(title.as_bytes());
    exclusive(|t| {
        let i = (1..N)
            .find(|&i| t.slots[i].state == State::Exited)
            .ok_or("No free job slot")?;
        let pid = t.next;
        t.next = pid.checked_add(1).ok_or("PID exhausted")?;
        let end = top(i);
        let low = end - paging::STACK_BYTES;
        let sp = end - FRAME;
        let frame = if kind.is_user() {
            t.spaces[i].prepare(mode, image)
        } else {
            [job_start as *const () as usize, 8, 0x202, end, 16]
        };
        // SAFETY: this inactive, exclusively owned mapped stack cannot be selected
        // until publication. Mirror save_gprs and the five-word IRETQ frame.
        unsafe {
            (low as *mut u8).write_bytes(0, paging::STACK_BYTES);
            (low as *mut usize).write(COOKIE);
            ((sp + 15 * 8) as *mut [usize; 5]).write(frame);
        }
        WORK[i].store(0, Relaxed);
        t.slots[i] = Slot {
            pid,
            kind,
            state: State::Ready,
            sp,
            cuts: 0,
            samples: 0,
            fault: 0,
            last_call: timer::ticks(),
            name,
            ..EMPTY
        };
        Ok(pid)
    })
}

pub fn kill(pid: u64) -> Result<(), &'static str> {
    if pid <= 1 {
        return Err("Protected PID");
    }
    exclusive(|t| {
        // Only suspended, resource-free jobs may be discarded.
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

// int 0x80: RAX number/result, RDI exit value or PID, ESI message. No pointers.
// Return value to the assembly stub: resume, sleep, or retire this slot.
#[no_mangle]
extern "C" fn biz_syscall(frame: *mut [u64; 20]) -> usize {
    // SAFETY: save_gprs builds this frame on the supervisor RSP0 stack.
    let regs = unsafe { &mut *frame };
    if regs[16] & 3 != 3 {
        regs[14] = u64::MAX;
        return 0;
    }
    exclusive(|t| {
        let i = t.current;
        t.slots[i].last_call = timer::ticks();
        let job = &t.slots[i];
        assert!(job.kind.is_user());
        let caller = job.pid;
        regs[14] =
            match regs[14] {
                1 => job.pid,
                2 => timer::ticks(),
                3 => {
                    regs[14] = 0;
                    return 1;
                }
                4 => {
                    WORK[i].store(regs[8], Relaxed);
                    return 2;
                }
                // Fixed-size values only, never dereference a userspace address.
                5 => match t
                    .slots
                    .iter_mut()
                    .find(|s| s.pid == regs[8] && s.kind.is_user() && s.state != State::Exited)
                {
                    Some(peer) => peer.deliver(i, caller, regs[9] as u32),
                    None => (-3i64) as u64,
                },
                6 => t.slots[i].receive(),
                7 => t.slots[i].queue_status(),
                8 => t.slots[i].set_limit(regs[8]),
                9 => {
                    t.slots[i].restricted = true;
                    t.slots[i].grants = [(0, false); N];
                    0
                }
                10 if regs[9] <= 2 => {
                    match t.slots.iter().position(|s| {
                        s.pid == regs[8] && s.kind.is_user() && s.state != State::Exited
                    }) {
                        Some(peer) => {
                            t.slots[i].grants[peer] = if regs[9] == 0 {
                                (0, false)
                            } else {
                                (regs[8], regs[9] == 2)
                            };
                            0
                        }
                        None => (-3i64) as u64,
                    }
                }
                10 => (-22i64) as u64,
                11 => job.last_sender,
                _ => (-38i64) as u64,
            };
        0
    })
}

#[no_mangle]
extern "C" fn biz_zero_write(address: usize) -> usize {
    exclusive(|t| {
        usize::from(
            t.slots[t.current].kind.is_user() && t.spaces[t.current].resolve_zero_write(address),
        )
    })
}
#[no_mangle]
extern "C" fn biz_user_fault(vector: u64, error: u64, rip: u64, addr: u64) {
    let pid = exclusive(|t| {
        let i = t.current;
        assert!(t.slots[i].kind.is_user());
        t.slots[i].fault = vector;
        WORK[i].store(error, Relaxed);
        t.slots[i].pid
    });
    let _ = writeln!(
        crate::serial::Log,
        "USER FAULT PID={pid} VECTOR={vector} ERR={error:#x} RIP={rip:#x} CR2={addr:#x}"
    );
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
    // Attribute only hardware timer samples, never software yields.
    if reason == 0 {
        prev.samples = prev.samples.saturating_add(1);
    }
    prev.sp = sp;
    prev.state = match reason {
        1 if old != 0 => State::Sleeping(now.wrapping_add(10)),
        2 if old != 0 => State::Exited,
        _ => State::Ready,
    };
    // Only timer interrupts can extend a slice. Sleep and exit always yield.
    let extend = reason == 0 && old != 0 && prev.remaining > 0;
    if extend {
        prev.remaining -= 1;
    }
    for step in usize::from(!extend)..=N {
        let i = (old + step) % N;
        let s = &mut t.slots[i];
        if matches!(s.state, State::Sleeping(until) if now.wrapping_sub(until) < (1 << 63)) {
            s.state = State::Ready;
        }
        if s.state == State::Ready {
            if step != 0 {
                s.remaining = s.weight - 1;
            }
            validate(i, s.sp);
            s.state = State::Running;
            t.current = i;
            if reason == 0 && old != i {
                t.slots[old].cuts = t.slots[old].cuts.saturating_add(1);
            }
            let user = t.slots[i].kind.is_user();
            if user {
                crate::interrupts::set_rsp0(top(i));
            }
            t.spaces[i].activate(t.kernel, user);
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
        Kind::Kernel | Kind::User | Kind::Biz => unreachable!(),
    }
}

// Kernel-only view. Copy counters under the same IRQ mask as slot metadata.
// Never hand the desktop stack pointers or mutable scheduler state.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Task {
    pub pid: u64,
    name: [u8; 40],
    kind: Kind,
    state: State,
    quiet: bool,
    pub pending: usize,
    pub limit: usize,
    pub restricted: bool,
    pub switches: u64,
    pub samples: u64,
    pub result: u64,
    pub fault: u64,
}
impl Task {
    pub fn name(&self) -> &str {
        match self.kind {
            Kind::Kernel => "Bız OS",
            Kind::Counter => "counter",
            Kind::Once => "once",
            Kind::Pulse => "pulse",
            Kind::User => "user",
            Kind::Biz => core::str::from_utf8(&self.name)
                .unwrap_or("")
                .trim_end_matches('\0'),
        }
    }
    pub fn status(&self) -> &'static str {
        match self.state {
            State::Ready if self.quiet => "5 sn çağrı yok",
            State::Ready => "Hazır",
            State::Running => "Çalışıyor",
            State::Sleeping(_) => "Uykuda",
            State::Exited if self.fault != 0 => "Hata",
            State::Exited => "Bitti",
        }
    }
    pub fn stoppable(&self) -> bool {
        self.pid > 1 && self.state != State::Exited
    }
    pub fn user(&self) -> bool {
        self.kind.is_user()
    }
    // Assigned pages, not RSS. Exited slots no longer own the reserved pool.
    pub fn assigned_kib(&self) -> Option<usize> {
        if self.pid <= 1 {
            return None;
        }
        if self.state == State::Exited {
            return Some(0);
        }
        let private = if self.user() {
            crate::user::SPACE_PAGES * crate::memory::PAGE as usize
        } else {
            0
        };
        Some((paging::STACK_BYTES + private) / 1024)
    }
}
pub type Snapshot = [Task; N];
pub fn snapshot() -> Snapshot {
    exclusive(|t| {
        core::array::from_fn(|i| {
            let s = t.slots[i];
            Task {
                pid: s.pid,
                quiet: s.kind.is_user()
                    && s.state == State::Ready
                    && timer::ticks().wrapping_sub(s.last_call) >= 500,
                name: s.name,
                kind: s.kind,
                state: s.state,
                pending: s.pending,
                limit: s.limit,
                restricted: s.restricted,
                switches: s.cuts,
                samples: s.samples,
                result: WORK[i].load(Relaxed),
                fault: s.fault,
            }
        })
    })
}
pub fn command(cmd: &str, args: &str, out: &mut impl Write) {
    let arg = args.trim();
    match cmd {
        "priority" => {
            let mut parts = arg.split_whitespace();
            let pid = parts
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let weight = parts.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
            if pid > 1
                && (1..=4).contains(&weight)
                && parts.next().is_none()
                && exclusive(|t| {
                    if let Some(job) = t
                        .slots
                        .iter_mut()
                        .find(|s| s.pid == pid && s.state != State::Exited)
                    {
                        job.weight = weight;
                        job.remaining = 0;
                        true
                    } else {
                        false
                    }
                })
            {
                let _ = writeln!(out, "PID {pid} weight {weight}");
            } else {
                let _ = writeln!(out, "priority <active PID> <1-4>");
            }
        }
        "ps" => {
            let slots = snapshot();
            let _ = writeln!(out, "PID Job State IRQ-switches Work/Result Fault");
            for s in &slots {
                if s.pid != 0 {
                    let _ = writeln!(
                        out,
                        "{} {:?} {:?} {} {} {}",
                        s.pid, s.kind, s.state, s.switches, s.result, s.fault
                    );
                }
            }
        }
        "run" => {
            let kind = match arg {
                "counter" => Kind::Counter,
                "pulse" => Kind::Pulse,
                "once" => Kind::Once,
                "user" => Kind::User,
                _ => {
                    let _ = writeln!(out, "run counter|pulse|once|user|<file.biz>");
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
    let mut port = Slot {
        restricted: true,
        pid: 8,
        limit: 1,
        ..EMPTY
    };
    assert_eq!(port.deliver(1, 4, 10), (-13i64) as u64);
    port.grants[1] = (4, true);
    assert_eq!(port.deliver(1, 5, 10), (-13i64) as u64);
    assert_eq!(port.deliver(2, 8, 0), 0);
    assert_eq!(port.deliver(1, 4, 10), (-11i64) as u64);
    assert_eq!(port.receive(), 0);
    assert_eq!(port.deliver(1, 4, 10), 0);
    assert_eq!(port.deliver(1, 4, 11), (-13i64) as u64);
    assert_eq!(port.receive(), 10);
    assert_eq!(port.last_sender, 4);
    crate::serial::send("PORT RIGHTS OK\n");
    let mut ring = EMPTY;
    assert_eq!(ring.set_limit(0), (-22i64) as u64);
    assert_eq!(ring.set_limit(9), (-22i64) as u64);
    assert_eq!(ring.set_limit(2), 0);
    assert_eq!(ring.send(0, 1), 0);
    for v in 1..32 {
        assert_eq!(ring.send(v, 1), 0);
        assert_eq!(ring.set_limit(1), (-16i64) as u64);
        assert_eq!(ring.queue_status(), (2u64 << 32) | 2);
        assert_eq!(ring.send(42, 1), (-11i64) as u64);
        assert_eq!(ring.receive(), u64::from(v - 1));
    }
    assert_eq!(ring.receive(), 31);
    crate::serial::send("IPC LIMIT WRAP OK\n");
    let mut mailbox = EMPTY;
    for v in 0..8 {
        assert_eq!(mailbox.send(v, 1), 0);
    }
    assert_eq!(mailbox.send(9, 1), (-11i64) as u64);
    for v in 0..8 {
        assert_eq!(mailbox.receive(), v);
    }
    assert_eq!(mailbox.receive(), (-11i64) as u64);
    crate::serial::send("MAILBOX FIFO OK\n");
    let a = spawn(Kind::Counter).unwrap();
    exclusive(|t| t.slots[1].weight = 3);
    let b = spawn(Kind::Counter).unwrap();
    let c = spawn(Kind::Pulse).unwrap();
    let tasks = snapshot();
    assert!(!tasks[0].stoppable());
    assert_eq!(tasks[0].assigned_kib(), None);
    assert_eq!(tasks[1].assigned_kib(), Some(32));
    assert_eq!(tasks[3].name(), "pulse");
    assert!(spawn(Kind::Once).is_err());
    assert!(kill(1).is_err() && kill(0).is_err());
    wait(|| WORK[3].load(Relaxed) >= 2);
    let before = [WORK[1].load(Relaxed), WORK[2].load(Relaxed)];
    assert!(before.iter().all(|&v| v > 0));
    wait(|| WORK[1].load(Relaxed) > before[0] && WORK[2].load(Relaxed) > before[1]);
    assert!(exclusive(
        |t| t.current == 0 && t.slots[..3].iter().all(|s| s.cuts >= 2)
    ));
    assert!(exclusive(|t| t.slots[1].samples > t.slots[1].cuts));
    crate::serial::send("WEIGHTED SLICE OK\n");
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
    // Publish both before the next tick so their stack lifetimes overlap.
    let (first, second) = {
        // SAFETY: boot probe runs with IRQ0 enabled. spawn preserves IF.
        unsafe {
            asm!("cli");
        }
        let pair = (spawn(Kind::User).unwrap(), spawn(Kind::User).unwrap());
        exclusive(|t| {
            for (receiver, sender, peer) in [(1, 2, pair.1), (2, 1, pair.0)] {
                let s = &mut t.slots[receiver];
                s.restricted = true;
                s.grants[sender] = (peer, true);
                // SAFETY: neither task has run. save_gprs places R14 at word 1.
                // Normal launches leave it zero and skip the peer exchange.
                unsafe {
                    (s.sp as *mut u64).add(1).write(peer);
                }
            }
        });
        let tasks = snapshot();
        assert!(tasks[1].user() && tasks[1].stoppable());
        assert_eq!(tasks[1].assigned_kib(), Some(60));
        unsafe {
            asm!("sti");
        }
        pair
    };
    wait(|| exclusive(|t| t.slots[1..=2].iter().all(|s| s.state == State::Exited)));
    for (i, pid) in [(1, first), (2, second)] {
        let slot = exclusive(|t| t.slots[i]);
        assert_eq!(slot.fault, 0);
        assert!(slot.cuts > 0);
        assert_eq!(WORK[i].load(Relaxed), pid);
    }
    crate::serial::send("PORT PEER EXCHANGE OK\n");
    crate::serial::send("ZERO PAGE ISOLATION OK\n");
    crate::serial::send("RING3 SYSCALL ISOLATION OK\n");
    for (mode, vector, error) in [(1, 14, 5), (2, 14, 7), (3, 14, 21), (4, 13, 0)] {
        launch(Kind::User, mode, None, "").unwrap();
        wait(|| exclusive(|t| t.slots[1].state == State::Exited));
        assert_eq!(exclusive(|t| t.slots[1].fault), vector);
        assert_eq!(WORK[1].load(Relaxed), error);
    }
    let last = spawn(Kind::User).unwrap();
    wait(|| exclusive(|t| t.slots[1].state == State::Exited));
    assert_eq!(WORK[1].load(Relaxed), last);
    assert_eq!(crate::user::root(), exclusive(|t| t.kernel));
    crate::serial::send("USER FAULT RECOVERY OK\n");
    crate::biz::check();
    let fs = crate::biz::volume();
    for _ in 0..2 {
        let pid = crate::biz::run(&fs, "/sum.biz").unwrap();
        wait(|| exclusive(|t| t.slots[1].state == State::Exited));
        let slot = exclusive(|t| t.slots[1]);
        assert_eq!(slot.pid, pid);
        let row = snapshot()[1];
        assert_eq!(row.name(), "sum.biz");
        assert_eq!(row.assigned_kib(), Some(0));
        assert!(!row.stoppable());
        assert_eq!(slot.kind, Kind::Biz);
        assert_eq!(slot.fault, 0);
        assert_eq!(WORK[1].load(Relaxed), 55);
    }
    crate::serial::send("BIZ RING3 EXIT 55 OK\n");
}
