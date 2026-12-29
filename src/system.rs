use core::arch::asm;

// Ring 0 port I/O for the QEMU PC devices. These wrappers are crate-private.
pub(crate) fn input(port: u16) -> u8 {
    let v;
    // Read one byte from the selected device register.
    unsafe { asm!("in al, dx", in("dx") port,out("al") v) }
    v
}
pub(crate) fn out(port: u16, value: u8) {
    // Write one byte to the selected device register.
    unsafe { asm!("out dx, al", in("dx") port,in("al") value) }
}
pub(crate) fn read32(port: u16) -> u32 {
    let v;
    // PCI data or the ACPI PM timer is a 32-bit register.
    unsafe { asm!("in eax, dx", in("dx") port,out("eax") v) }
    v
}
fn lpc(offset: u32) -> u32 {
    // Select PCI bus 0, device 31, function 0. No configuration data writes.
    unsafe { asm!("out dx, eax",in("dx") 0xcf8u16,in("eax") 0x8000_f800u32|offset) }
    read32(0xcfc)
}
pub struct System {
    pub audio: Option<crate::audio::Audio>,
    #[cfg(feature = "net-tests")]
    pub page: Option<alloc::string::String>,
    pub scheduler: crate::scheduler::Scheduler,
    pm: Option<u16>,
    pub clock: crate::timer::Clock,
}
impl System {
    pub fn new() -> Self {
        // Q35 ICH9 LPC bridge. Reject absent or unconfigured PM hardware.
        let pm = if lpc(0) == 0x2918_8086 && lpc(0x44) & 0x80 != 0 {
            let base = (lpc(0x40) & 0xff80) as u16;
            (base != 0).then_some(base)
        } else {
            None
        };
        Self {
            #[cfg(feature = "net-tests")]
            page: None,
            audio: None,
            pm,
            scheduler: crate::scheduler::Scheduler::new(),
            clock: crate::timer::Clock::new(pm),
        }
    }
    pub fn service(&mut self) {
        if let Some(a) = &mut self.audio {
            a.service()
        }
        let deadline = STOP.load(core::sync::atomic::Ordering::Relaxed);
        if deadline != 0 && crate::timer::ticks() >= deadline {
            out(0x61, input(0x61) & !3);
            STOP.store(0, core::sync::atomic::Ordering::Relaxed);
            crate::serial::send("PIT2 STOP\n");
        }
        self.clock.sample();
        self.scheduler.run_one();
    }
    pub fn shutdown(&self) {
        if let Some(base) = self.pm {
            // QEMU ICH9 PM1_CNT: SLP_TYP=0, SLP_EN=1.
            unsafe { asm!("out dx, ax",in("dx") base+4,in("ax") 0x2000u16) }
        }
    }
    pub fn reboot(&self) {
        if self.pm.is_some() {
            out(0xcf9, 0x06)
        }
    }
}
fn cmos(index: u8) -> u8 {
    out(0x70, index);
    input(0x71)
}
static DATE: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
pub fn date() -> Option<(i32, i32, i32)> {
    let [day, month, year, _] = DATE
        .load(core::sync::atomic::Ordering::Relaxed)
        .to_le_bytes();
    (day > 0).then_some((2000 + i32::from(year), month.into(), day.into()))
}
pub fn time() -> Option<(u8, u8, u8)> {
    for _ in 0..10000 {
        if cmos(0x0a) & 0x80 != 0 {
            continue;
        }
        let mode = cmos(0x0b);
        let sec = cmos(0);
        let min = cmos(2);
        let hour = cmos(4);
        let calendar = [cmos(7), cmos(8), cmos(9)];
        if cmos(0x0a) & 0x80 != 0 || sec != cmos(0) {
            continue;
        }
        let decode = |n: u8| {
            if mode & 4 == 0 {
                (n >> 4) * 10 + (n & 15)
            } else {
                n
            }
        };
        let [day, month, year] = calendar.map(decode);
        if (1..=31).contains(&day) && (1..=12).contains(&month) && year < 100 {
            DATE.store(
                u32::from_le_bytes([day, month, year, 0]),
                core::sync::atomic::Ordering::Relaxed,
            );
        }
        let mut h = decode(hour & 127);
        if mode & 2 == 0 {
            h = h % 12 + if hour & 128 != 0 { 12 } else { 0 }
        }
        let (m, s) = (decode(min), decode(sec));
        return (h < 24 && m < 60 && s < 60).then_some((h, m, s));
    }
    None
}
pub fn halt() -> ! {
    loop {
        // Stop this single CPU after a fatal error.
        unsafe { asm!("cli", "hlt") }
    }
}

// Channel 2 drives only the PC speaker, IRQ0 uses channel 0.
static STOP: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
pub fn beep() {
    let divisor = 1193182u32 / 880;
    out(0x43, 0xb6);
    out(0x42, divisor as u8);
    out(0x42, (divisor >> 8) as u8);
    out(0x61, input(0x61) | 3);
    STOP.store(
        crate::timer::ticks() + 15,
        core::sync::atomic::Ordering::Relaxed,
    );
}
