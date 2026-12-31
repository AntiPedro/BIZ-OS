//! Driver attachment registry. Resources stay owned by each driver.
//! Probing is explicit so this layer never scans or binds extra hardware.
use core::{
    fmt::Write,
    sync::atomic::{AtomicU64, AtomicU8, Ordering},
};
#[derive(Clone, Copy)]
pub enum Device {
    Display,
    Keyboard,
    Mouse,
    Audio,
    Volume,
    Gpu,
}
pub const ALL: [Device; 6] = [
    Device::Display,
    Device::Keyboard,
    Device::Mouse,
    Device::Audio,
    Device::Volume,
    Device::Gpu,
];
static STATE: [AtomicU8; ALL.len()] = [const { AtomicU8::new(0) }; ALL.len()];
static TRANSFERS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
impl Device {
    pub fn attach<T>(self, probe: impl FnOnce() -> Option<T>) -> Option<T> {
        let d = probe();
        self.set(d.is_some());
        d
    }
    pub fn set(self, present: bool) {
        STATE[self as usize].store(if present { 2 } else { 1 }, Ordering::Release);
    }
    pub fn failed(self) {
        STATE[self as usize].store(3, Ordering::Release);
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Display => "Limine framebuffer",
            Self::Keyboard => "PS/2 keyboard",
            Self::Mouse => "PS/2 mouse",
            Self::Audio => "AC97",
            Self::Volume => "VirtIO block volume",
            Self::Gpu => "VirtIO GPU",
        }
    }
    pub fn state(self) -> &'static str {
        match STATE[self as usize].load(Ordering::Acquire) {
            1 => "offline",
            2 => "online",
            3 => "fault",
            _ => "unprobed",
        }
    }
}
pub fn transfer(bytes: u64) {
    TRANSFERS.fetch_add(1, Ordering::Relaxed);
    BYTES.fetch_add(bytes, Ordering::Relaxed);
}
pub fn gpu_stats() -> (u64, u64) {
    (
        TRANSFERS.load(Ordering::Relaxed),
        BYTES.load(Ordering::Relaxed),
    )
}
pub fn report(out: &mut impl Write) {
    for device in ALL {
        let _ = writeln!(out, "{} {}", device.name(), device.state());
    }
    let (n, bytes) = gpu_stats();
    let _ = writeln!(out, "GPU transfers={n} bytes={bytes}");
}
