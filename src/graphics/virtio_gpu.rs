//! Optional secondary QEMU virtio-gpu on 00:06.0. Modern PCI_CFG access,
//! one polled split queue and an independent 2D scanout. VGA stays usable.
use super::canvas::Canvas;
use crate::{
    memory::{Frame, Frames},
    system::read32,
    timer,
};
use alloc::vec::Vec;
use core::{
    arch::asm,
    sync::atomic::{fence, Ordering},
};

fn port(reg: u32) {
    // Only the designated slot is ever selected.
    unsafe { asm!("out dx,eax",in("dx")0xcf8u16,in("eax")0x80003000u32|reg) }
}
fn read(reg: u32) -> u32 {
    port(reg);
    read32(0xcfc)
}
fn write(reg: u32, v: u32) {
    port(reg);
    // Caller has validated the PCI vendor/device and capability offsets.
    unsafe { asm!("out dx,eax",in("dx")0xcfcu16,in("eax")v) }
}
struct Transport {
    cfg: u32,
    common: u32,
    notify: u32,
    mul: u32,
    bar: u32,
}
impl Transport {
    fn probe() -> Option<Self> {
        if read(0) != 0x1050_1af4 {
            return None;
        }
        let mut p = read(0x34) & 0xfc;
        let mut common = None;
        let mut notify = None;
        let mut cfg = None;
        for _ in 0..48 {
            if !(0x40..=0xfc).contains(&p) {
                break;
            }
            let cap = read(p);
            if cap & 255 == 9 && p <= 0xec {
                match cap >> 24 {
                    1 if read(p + 12) >= 56 => common = Some((read(p + 4) & 255, read(p + 8))),
                    2 => notify = Some((read(p + 4) & 255, read(p + 8), read(p + 16))),
                    5 => cfg = Some(p),
                    _ => {}
                }
            }
            p = (cap >> 8) & 0xfc;
        }
        let (bar, common) = common?;
        let (other, notify, mul) = notify?;
        if bar != other || bar > 5 || common > 0xffff || notify > 0xffff {
            return None;
        }
        let cfg = cfg?;
        let cmd = read(4) as u16 | 6;
        // Enable memory and DMA only for this optional virtual GPU.
        unsafe { asm!("out dx,ax",in("dx")0xcfcu16,in("ax")cmd) }
        Some(Self {
            cfg,
            common,
            notify,
            mul,
            bar,
        })
    }
    fn select(&self, off: u32, len: u32) {
        write(self.cfg + 4, self.bar);
        write(self.cfg + 8, off);
        write(self.cfg + 12, len);
    }
    fn get(&self, off: u32, len: u32) -> u32 {
        self.select(self.common + off, len);
        read(self.cfg + 16) & (u32::MAX >> (32 - len * 8))
    }
    fn set(&self, off: u32, len: u32, v: u32) {
        self.select(self.common + off, len);
        write(self.cfg + 16, v);
    }
}
pub struct Gpu {
    pci: Transport,
    queue: Frame,
    base: *mut u8,
    door: u32,
    index: u16,
    image: Vec<Frame>,
    offset: u64,
    w: usize,
    h: usize,
    live: bool,
    initialized: bool,
    cursor: Option<crate::mouse::Pointer>,
}
impl Gpu {
    pub fn attach(frames: &mut Frames, c: &Canvas<'_>) -> Option<Self> {
        let pci = Transport::probe()?;
        pci.set(20, 1, 0);
        if pci.get(20, 1) != 0 {
            return None;
        }
        pci.set(20, 1, 1);
        pci.set(20, 1, 3);
        pci.set(0, 4, 1);
        if pci.get(4, 4) & 1 == 0 {
            return None;
        }
        for bank in 0..2 {
            pci.set(8, 4, bank);
            pci.set(12, 4, bank);
        }
        pci.set(20, 1, 11);
        if pci.get(20, 1) != 11 {
            return None;
        }
        pci.set(22, 2, 0);
        if pci.get(24, 2) < 8 || pci.get(28, 2) != 0 {
            return None;
        }
        let door = pci
            .notify
            .checked_add(pci.get(30, 2).checked_mul(pci.mul)?)?;
        let queue = frames.take()?;
        let addr = queue.address();
        let base = (addr + frames.offset) as *mut u8;
        pci.set(24, 2, 8);
        for (reg, delta) in [(32, 0), (40, 128), (48, 160)] {
            let a = addr + delta;
            pci.set(reg, 4, a as u32);
            pci.set(reg + 4, 4, (a >> 32) as u32);
        }
        // Page offsets 0/128/160 hold descriptors, avail and used. The
        // remaining bytes hold request and reply. DMA pages stay pinned.
        unsafe { base.add(128).cast::<u16>().write_volatile(1) }
        pci.set(28, 2, 1);
        pci.set(20, 1, 15);
        let (w, h) = c.screen.dimensions();
        let mut g = Self {
            pci,
            queue,
            base,
            door,
            index: 0,
            image: Vec::new(),
            offset: frames.offset,
            w,
            h,
            live: true,
            initialized: false,
            cursor: None,
        };
        g.submit(0x100, &[], 0x1101)?;
        g.submit(0x101, &[1, 2, w as u32, h as u32], 0x1100)?;
        let n = (w * h).div_ceil(1024);
        g.image.try_reserve_exact(n).ok()?;
        let mut entries = alloc::vec![1, 0];
        for _ in 0..n {
            let frame = frames.take()?;
            let a = frame.address();
            if g.image.last().is_some_and(|f| f.address() + 4096 == a) {
                let len = entries.len();
                entries[len - 2] += 4096;
            } else {
                if entries.len() > 360 {
                    return None;
                }
                entries.extend([a as u32, (a >> 32) as u32, 4096, 0]);
                entries[1] += 1;
            }
            g.image.push(frame);
        }
        g.submit(0x106, &entries, 0x1100)?;
        g.submit(0x103, &[0, 0, w as u32, h as u32, 0, 1], 0x1100)?;
        if c.native_xrgb() {
            crate::serial::send("GPU XRGB DMA READY\n");
        }
        Some(g)
    }
    fn submit(&mut self, op: u32, args: &[u32], expected: u32) -> Option<()> {
        if args.len() > 380 {
            return None;
        }
        let p = self.base;
        let a = self.queue.address();
        let i = self.index;
        // Two descriptors, request at 256 and reply at 2048. No reuse
        // until the device publishes used.idx. Failure retires the queue.
        unsafe {
            let req = p.add(256).cast::<u32>();
            req.write_bytes(0, 6);
            req.write(op);
            req.add(6)
                .copy_from_nonoverlapping(args.as_ptr(), args.len());
            p.add(2048).write_bytes(0, 2048);
            p.cast::<u64>().write(a + 256);
            p.add(8).cast::<u32>().write((24 + args.len() * 4) as u32);
            p.add(12).cast::<u32>().write(0x10001);
            p.add(16).cast::<u64>().write(a + 2048);
            p.add(24).cast::<u32>().write(2048);
            p.add(28).cast::<u32>().write(2);
            p.add(132 + 2 * (i as usize % 8))
                .cast::<u16>()
                .write_volatile(0);
            fence(Ordering::SeqCst);
            self.index = i.wrapping_add(1);
            p.add(130).cast::<u16>().write_volatile(self.index);
            fence(Ordering::SeqCst);
            self.pci.select(self.door, 2);
            write(self.pci.cfg + 16, 0);
            let start = timer::ticks();
            let mut budget = 10_000_000u32;
            while p.add(162).cast::<u16>().read_volatile() != self.index {
                budget -= 1;
                if budget == 0 || timer::ticks().wrapping_sub(start) > 100 {
                    return None;
                }
                core::hint::spin_loop();
            }
            fence(Ordering::SeqCst);
            (p.add(2048).cast::<u32>().read_volatile() == expected).then_some(())
        }
    }
    // Include both cursor footprints in the device damage region. The
    // backing store always starts from the clean compositor image.
    pub fn present(
        &mut self,
        c: &Canvas<'_>,
        dirty: Option<super::canvas::Rect>,
        pointer: crate::mouse::Pointer,
    ) -> bool {
        use super::canvas::Rect;
        if dirty.is_none()
            && self
                .cursor
                .is_some_and(|p| (p.x, p.y) == (pointer.x, pointer.y))
        {
            return self.live;
        }
        let old = self.cursor.replace(pointer);
        let footprint = |p: crate::mouse::Pointer| Rect::new(p.x, p.y, 14, 20);
        let mut r = dirty.unwrap_or_else(|| footprint(pointer));
        if let Some(previous) = old {
            if (previous.x, previous.y) != (pointer.x, pointer.y) {
                let prior = footprint(previous);
                let current = footprint(pointer);
                let joined = r.union(prior).union(current);
                // Avoid staging the entire diagonal of a long cursor jump.
                if dirty.is_none() && joined.w * joined.h > 16384 {
                    return self.transfer(c, prior) && self.transfer(c, current);
                }
                if dirty.is_some() && joined.w * joined.h > r.w * r.h + 32768 {
                    return self.transfer(c, r)
                        && self.transfer(c, prior)
                        && self.transfer(c, current);
                }
                r = joined;
            }
        }
        self.transfer(c, r)
    }
    pub fn flush(&mut self, c: &Canvas<'_>, area: super::canvas::Rect) -> bool {
        self.cursor = None;
        self.transfer(c, area)
    }
    fn transfer(&mut self, c: &Canvas<'_>, area: super::canvas::Rect) -> bool {
        if !self.live || (self.w, self.h) != c.screen.dimensions() {
            crate::devices::Device::Gpu.failed();
            return false;
        }
        let r = c.output_region(area);
        if r.w == 0 || r.h == 0 {
            return true;
        }
        let native = c.native_xrgb();
        let (mut first, mut end) = if native && self.initialized {
            (r.bottom(), r.y)
        } else {
            (r.y, r.bottom())
        };
        for y in r.y..r.bottom() {
            let mut x = r.x as usize;
            while x < r.right() as usize {
                let i = y as usize * self.w + x;
                let n = (1024 - i % 1024).min(r.right() as usize - x);
                let dst = ((self.image[i / 1024].address() + self.offset) as *mut u32)
                    .wrapping_add(i % 1024);
                // DMA is idle between synchronous transfers. Page runs are
                // bounded by the rectangular damage and the frame length.
                unsafe {
                    if native {
                        if c.stage_run(i, dst, n) {
                            first = first.min(y);
                            end = end.max(y + 1);
                        }
                    } else {
                        for j in 0..n {
                            dst.add(j).write(c.output_rgb(x + j, y as usize))
                        }
                    }
                }
                x += n;
            }
        }
        if let Some(pointer) = self.cursor {
            super::cursor::raster(c, pointer, |x, y, fg, alpha| {
                if x < self.w && y < self.h && r.contains(x as i32, y as i32) {
                    first = first.min(y as i32);
                    end = end.max(y as i32 + 1);
                    let i = y * self.w + x;
                    let addr = self.image[i / 1024].address() + self.offset;
                    let rgb = super::color::mix(c.output_rgb(x, y), fg, alpha);
                    // The clipped coordinates index one owned DMA page.
                    unsafe { (addr as *mut u32).add(i % 1024).write(rgb) }
                }
            });
        }
        if end <= first {
            return true;
        }
        let r = super::canvas::Rect::new(r.x, first, r.w, end - first);
        let offset = 4 * (r.y as usize * self.w + r.x as usize);
        let (x, y, w, h) = (r.x as u32, r.y as u32, r.w as u32, r.h as u32);
        self.live = self
            .submit(0x105, &[x, y, w, h, offset as u32, 0, 1, 0], 0x1100)
            .is_some()
            && self.submit(0x104, &[x, y, w, h, 1, 0], 0x1100).is_some();
        if self.live {
            self.initialized = true;
            crate::devices::transfer(u64::from(w) * u64::from(h) * 4);
        } else {
            crate::devices::Device::Gpu.failed();
        }
        self.live
    }
}
