use crate::system::{out, read32};
use core::sync::atomic::{AtomicU64, Ordering};

#[no_mangle]
static PIT_TICKS: AtomicU64 = AtomicU64::new(0);
const DIVISOR: u16 = 11932;
const PM_HZ: u64 = 3_579_545;
const MODULUS: u64 = 1 << 24;

pub struct Clock {
    port: Option<u16>,
    last: u64,
    elapsed: u64,
    previous_tick: u64,
}

impl Clock {
    pub fn new(base: Option<u16>) -> Self {
        let port = base.map(|p| p + 8);
        Self {
            port,
            last: port.map_or(0, counter),
            elapsed: 0,
            previous_tick: 0,
        }
    }

    pub fn sample(&mut self) {
        let Some(port) = self.port else { return };
        let now = counter(port);
        let ticks = PIT_TICKS.load(Ordering::Relaxed);
        let delta = now.wrapping_sub(self.last) & (MODULUS - 1);
        // The independent PIT clock disambiguates long gaps between samples.
        // One PIT input cycle is approximately three ACPI PM timer cycles.
        let estimate = (ticks - self.previous_tick) * u64::from(DIVISOR) * 3;
        let wraps = (estimate.saturating_sub(delta) + MODULUS / 2) / MODULUS;
        self.elapsed += delta + wraps * MODULUS;
        self.last = now;
        self.previous_tick = ticks;
    }

    // Read the free-running ACPI clock without changing uptime accounting.
    pub fn stamp(&self) -> Option<u64> {
        self.port.map(counter)
    }
    pub fn render_us(&self, start: Option<u64>) -> Option<u64> {
        let cycles = self.stamp()?.wrapping_sub(start?) & (MODULUS - 1);
        Some(cycles * 1_000_000 / PM_HZ)
    }
    pub fn seconds(&self) -> Option<u64> {
        self.port.map(|_| self.elapsed / PM_HZ)
    }
}

fn counter(port: u16) -> u64 {
    u64::from(read32(port)) & (MODULUS - 1)
}

pub fn start() {
    // Remap the legacy PICs and unmask IRQ0 only. Keyboard stays polled.
    for (port, value) in [
        (0x20, 0x11),
        (0xa0, 0x11),
        (0x21, 32),
        (0xa1, 40),
        (0x21, 4),
        (0xa1, 2),
        (0x21, 1),
        (0xa1, 1),
        (0xa1, 0xff),
        (0x21, 0xfe),
    ] {
        out(port, value);
    }
    out(0x43, 0x34);
    out(0x40, DIVISOR as u8);
    out(0x40, (DIVISOR >> 8) as u8);
    // The timer and spurious IRQ7 gates are installed before enabling interrupts.
    unsafe { core::arch::asm!("sti") }
}

pub fn ticks() -> u64 {
    PIT_TICKS.load(Ordering::Relaxed)
}
