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
fn read32(port: u16) -> u32 {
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
    pm: Option<u16>,
    last: u32,
    ticks: u64,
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
            pm,
            last: pm.map_or(0, |base| read32(base + 8)),
            ticks: 0,
        }
    }
    pub fn update(&mut self) {
        if let Some(base) = self.pm {
            // Poll more often than the 24-bit counter's 4.69 second wrap.
            let now = read32(base + 8);
            self.ticks += u64::from(now.wrapping_sub(self.last) & 0xff_ffff);
            self.last = now;
        }
    }
    pub fn uptime(&self) -> Option<u64> {
        self.pm.map(|_| self.ticks / 3_579_545)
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
pub fn time() -> Option<(u8, u8, u8)> {
    for _ in 0..10000 {
        if cmos(0x0a) & 0x80 != 0 {
            continue;
        }
        let mode = cmos(0x0b);
        let sec = cmos(0);
        let min = cmos(2);
        let hour = cmos(4);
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
