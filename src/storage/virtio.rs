//! Only the designated project image is admitted. No discovery of other disks.
use super::{Block, Fault, Result};
use crate::{
    memory::{Frames, PAGE},
    system::{input, out, read32},
};
use core::{
    arch::asm,
    ptr,
    sync::atomic::{fence, Ordering},
};

fn write32(port: u16, value: u32) {
    // The caller selects PCI configuration or a validated BAR0 register.
    unsafe { asm!("out dx, eax",in("dx") port,in("eax") value) }
}
fn write16(port: u16, value: u16) {
    // Word-sized queue select, notify and PCI command registers only.
    unsafe { asm!("out dx, ax",in("dx") port,in("ax") value) }
}
fn read16(port: u16) -> u16 {
    let value;
    // Queue size is a 16-bit device register.
    unsafe { asm!("in ax, dx",in("dx") port,out("ax") value) }
    value
}
fn pci(reg: u32) -> u32 {
    // Slot 00:05.0 is reserved for the CI device.
    write32(0xcf8, 0x8000_2800 | reg);
    read32(0xcfc)
}

pub struct Disk {
    port: u16,
    phys: u64,
    base: *mut u8,
    index: u16,
    ready: bool,
}
impl Disk {
    pub fn attach(frames: &mut Frames) -> Result<Self> {
        if !cfg!(feature = "disk-tests") || pci(0) != 0x1001_1af4 {
            return Err(Fault::Device);
        }
        let bar = pci(0x10);
        if bar & 1 == 0 || !(0x1001..0xffe0).contains(&bar) {
            return Err(Fault::Device);
        }
        let port = (bar & !3) as u16;
        let command = pci(4) as u16;
        write16(0xcfc, command | 5);
        out(port + 18, 0);
        if input(port + 18) != 0 {
            return Err(Fault::Device);
        }
        out(port + 18, 1);
        out(port + 18, 3);
        let features = read32(port);
        if features & (1 << 5) != 0 || features & (1 << 9) == 0 {
            return Err(Fault::Device);
        }
        write32(port + 4, 1 << 9); // FLUSH only, no indirect or event-index extensions.
        write16(port + 14, 0);
        if read16(port + 12) != 128
            || read32(port + 8) != 0
            || read32(port + 20) != 8_388_608
            || read32(port + 24) != 0
        {
            return Err(Fault::Device);
        }
        // Queue descriptors + avail occupy page 0, used page 1 and request page 2.
        // Pin all three frames for the entire test boot, including timeout paths.
        let phys = frames.take().ok_or(Fault::Device)?.address();
        for i in 1..=2 {
            if frames.take().ok_or(Fault::Device)?.address() != phys + PAGE * i {
                return Err(Fault::Device);
            }
        }
        if phys >> 12 > u32::MAX as u64 {
            return Err(Fault::Device);
        }
        let base = (phys + frames.offset) as *mut u8;
        // The owned queue is zeroed and aligned. Suppress completion IRQs.
        unsafe { base.add(2048).cast::<u16>().write_volatile(1) }
        fence(Ordering::SeqCst);
        write32(port + 8, (phys >> 12) as u32);
        out(port + 18, 7);
        let mut disk = Self {
            port,
            phys,
            base,
            index: 0,
            ready: true,
        };
        let mut id = [0; 512];
        disk.request(8, 0, &mut id)?;
        if &id[..20] != b"BIZOS-CI-00000000001" {
            return Err(Fault::Device);
        }
        Ok(disk)
    }
    fn request(&mut self, kind: u32, sector: u64, data: &mut [u8; 512]) -> Result<()> {
        if !self.ready || sector >= 8_388_608 || (kind == 1 && !(16424..17448).contains(&sector)) {
            return Err(Fault::Device);
        }
        self.ready = false;
        let len = if kind == 8 { 20 } else { 512 };
        let slot = usize::from(self.index % 128);
        let next = self.index.wrapping_add(1);
        let base = self.base;
        // One live chain. All offsets below are aligned inside three pinned
        // pages. Only raw volatile accesses cross the device ownership boundary.
        unsafe {
            let desc = |i: usize, off: u64, size: u32, flags: u16, next: u16| {
                let d = base.add(16 * i);
                d.cast::<u64>().write_volatile(self.phys + off);
                d.add(8).cast::<u32>().write_volatile(size);
                d.add(12).cast::<u16>().write_volatile(flags);
                d.add(14).cast::<u16>().write_volatile(next);
            };
            let header = base.add(8192);
            header.cast::<u32>().write_volatile(kind);
            header.add(8).cast::<u64>().write_volatile(sector);
            if kind == 1 {
                ptr::copy_nonoverlapping(data.as_ptr(), header.add(16), 512)
            }
            header.add(528).write_volatile(255);
            desc(0, 8192, 16, 1, if kind == 4 { 2 } else { 1 });
            desc(1, 8208, len, if kind == 1 { 1 } else { 3 }, 2);
            desc(2, 8720, 1, 2, 0);
            base.add(2052 + slot * 2).cast::<u16>().write_volatile(0);
            fence(Ordering::SeqCst);
            base.add(2050).cast::<u16>().write_volatile(next);
            fence(Ordering::SeqCst);
            write16(self.port + 16, 0);
            let start = crate::timer::ticks();
            while base.add(4098).cast::<u16>().read_volatile() != next {
                if crate::timer::ticks().wrapping_sub(start) > 200 {
                    return Err(Fault::Timeout);
                }
                core::hint::spin_loop()
            }
            fence(Ordering::SeqCst);
            let elem = base.add(4100 + slot * 8).cast::<u32>();
            if elem.read_volatile() != 0 || header.add(528).read_volatile() != 0 {
                return Err(Fault::Io);
            }
            if matches!(kind, 0 | 8) {
                if elem.add(1).read_volatile() <= len {
                    return Err(Fault::Io);
                }
                ptr::copy_nonoverlapping(header.add(16), data.as_mut_ptr(), len as usize);
            }
        }
        self.index = next;
        self.ready = true;
        Ok(())
    }
}
impl Block for Disk {
    fn read(&mut self, sector: u64) -> Result<[u8; 512]> {
        let mut b = [0; 512];
        self.request(0, sector, &mut b)?;
        Ok(b)
    }
    fn write(&mut self, sector: u64, mut b: [u8; 512]) -> Result<()> {
        self.request(1, sector, &mut b)
    }
    fn flush(&mut self) -> Result<()> {
        self.request(4, 0, &mut [0; 512])
    }
}
