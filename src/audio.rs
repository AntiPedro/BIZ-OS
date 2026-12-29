//! QEMU AC97 PCM out, PCI 00:08.0. DMA ownership stays with this driver.
use crate::{
    memory::{Frame, Frames},
    system::{out, read32},
    vfs::{RamFs, Vfs},
};
use alloc::vec::Vec;
use core::{
    arch::asm,
    sync::atomic::{fence, Ordering},
};

fn send32(port: u16, value: u32) {
    // Only the PCI address selector and the validated descriptor port use dword writes.
    unsafe { asm!("out dx,eax",in("dx")port,in("eax")value) }
}
fn send16(port: u16, value: u16) {
    // PCI command or the two AC97 volume registers.
    unsafe { asm!("out dx,ax",in("dx")port,in("ax")value) }
}
fn pci(offset: u32) -> u32 {
    send32(0xcf8, 0x80004000 | offset);
    read32(0xcfc)
}
fn port(reg: u32) -> Option<u16> {
    let bar = pci(reg);
    ((0x1001..0xff00).contains(&bar) && bar & 1 != 0).then_some((bar & !3) as u16)
}
struct Clip<'a> {
    data: &'a [u8],
    rate: usize,
    channels: usize,
    bits: usize,
}
fn le(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}
fn size(b: &[u8], at: usize) -> usize {
    le(b, at) | (le(b, at + 2) << 16)
}
impl<'a> Clip<'a> {
    fn parse(b: &'a [u8]) -> Option<Self> {
        if b.len() < 44 || &b[..4] != b"RIFF" || size(b, 4) + 8 != b.len() || &b[8..12] != b"WAVE" {
            return None;
        }
        let mut data = None;
        let mut fmt = None;
        let mut rest = &b[12..];
        while !rest.is_empty() {
            if rest.len() < 8 {
                return None;
            }
            let n = size(rest, 4);
            let part = rest.get(8..8 + n)?;
            match &rest[..4] {
                b"fmt " if n >= 16 => fmt = Some(part),
                b"data" => data = Some(part),
                _ => {}
            }
            rest = rest.get(8 + n + (n & 1)..)?;
        }
        let fmt = fmt?;
        let rate = size(fmt, 4);
        let channels = le(fmt, 2);
        let bits = le(fmt, 14);
        let data = data?;
        let stride = channels * bits / 8;
        if le(fmt, 0) != 1
            || !(8000..=48000).contains(&rate)
            || !matches!(channels, 1 | 2)
            || !matches!(bits, 8 | 16)
            || le(fmt, 12) != stride
            || size(fmt, 8) != rate * stride
            || data.is_empty()
            || !data.len().is_multiple_of(stride)
        {
            return None;
        }
        Some(Self {
            data,
            channels,
            bits,
            rate,
        })
    }
    fn sample(&self, frame: usize, ch: usize) -> u16 {
        let i = frame * self.channels + ch.min(self.channels - 1);
        if self.bits == 8 {
            (u16::from(self.data[i]) ^ 128) << 8
        } else {
            le(self.data, 2 * i) as u16
        }
    }
}
pub struct Audio {
    io: u16,
    offset: u64,
    pages: Vec<Frame>,
    active: bool,
}
impl Audio {
    pub fn attach(frames: &mut Frames) -> Option<Self> {
        if pci(0) != 0x2415_8086 {
            return None;
        }
        let mix = port(16)?;
        let io = port(20)?;
        let mut pages = Vec::new();
        // 4096 bytes of 8 kHz mono expand to at most 24 stereo pages plus the list.
        for _ in 0..25 {
            let Some(p) = frames.take() else {
                for page in pages {
                    frames.release(page)
                }
                return None;
            };
            pages.push(p);
        }
        if pages.iter().any(|p| p.address() > u32::MAX as u64) {
            for page in pages {
                frames.release(page)
            }
            return None;
        }
        let command = pci(4) as u16;
        send16(0xcfc, command | 5);
        out(io + 0x1b, 2);
        send16(mix + 2, 0);
        send16(mix + 0x18, 0x0808);
        Some(Self {
            io,
            offset: frames.offset,
            pages,
            active: false,
        })
    }
    pub fn service(&mut self) {
        if self.active && crate::system::input(self.io + 0x16) & 1 != 0 {
            self.active = false;
            out(self.io + 0x1b, 0);
            crate::serial::send("PCM STOP\n");
        }
    }
    fn play(&mut self, clip: Clip<'_>) -> &'static str {
        if self.active {
            return "Audio busy";
        }
        let frames =
            (clip.data.len() * 8 / (clip.bits * clip.channels) * 48000).div_ceil(clip.rate);
        if frames > 24 * 1024 {
            return "Clip too long";
        }
        out(self.io + 0x1b, 2);
        if !(0..1000).any(|_| crate::system::input(self.io + 0x1b) & 3 == 0) {
            return "AC97 reset failed";
        }
        let entries = frames.div_ceil(1024);
        let list = self.pages[0].address();
        for i in 0..entries {
            let n = (frames - i * 1024).min(1024);
            let addr = self.pages[i + 1].address();
            // Playback is stopped. Each descriptor covers at most one owned page.
            let pcm =
                unsafe { core::slice::from_raw_parts_mut((addr + self.offset) as *mut u16, 2 * n) };
            for (j, pair) in pcm.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let frame = (i * 1024 + j) * clip.rate / 48000;
                pair[0] = clip.sample(frame, 0);
                pair[1] = clip.sample(frame, 1);
            }
            // The separate list page holds 24 aligned entries, each eight bytes.
            unsafe {
                ((list + self.offset) as *mut u64)
                    .add(i)
                    .write(addr | ((2 * n as u64) << 32))
            }
        }
        fence(Ordering::SeqCst);
        send32(self.io + 0x10, list as u32);
        out(self.io + 0x15, (entries - 1) as u8);
        out(self.io + 0x1b, 1);
        self.active = true;
        "PCM started"
    }
}
pub fn play(device: &mut Option<Audio>, fs: &RamFs, path: &str) -> &'static str {
    let Some(clip) = crate::tools::lookup(fs, path)
        .and_then(|id| fs.open(id, false).ok())
        .and_then(|h| fs.read(h).ok())
        .and_then(Clip::parse)
    else {
        return "Invalid PCM WAV";
    };
    device.as_mut().map_or("No AC97 device", |d| d.play(clip))
}
