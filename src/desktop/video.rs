//! Bounded, progressive YUV4MPEG2 clips. Decode one frame at a time.
use crate::{
    graphics::canvas::{Canvas, Rect},
    timer,
};
use alloc::vec::Vec;

pub(super) struct Video {
    w: usize,
    h: usize,
    frames: Vec<u8>,
    rate: u64,
    period: u64,
    start: u64,
    index: usize,
    paused: bool,
    rgb: Vec<u8>,
}
impl Video {
    pub fn open(data: &[u8]) -> Option<Self> {
        let newline = data.iter().position(|b| *b == 10)?;
        let header = core::str::from_utf8(&data[..newline]).ok()?;
        let mut w: usize = 0;
        let mut h: usize = 0;
        let mut rate = 0u64;
        let mut den = 0u64;
        for token in header.strip_prefix("YUV4MPEG2 ")?.split_ascii_whitespace() {
            let (key, value) = token.split_at_checked(1)?;
            match key {
                "W" => w = value.parse().ok()?,
                "H" => h = value.parse().ok()?,
                "F" => {
                    let (a, b) = value.split_once(':')?;
                    rate = a.parse().ok()?;
                    den = b.parse().ok()?;
                }
                "C" if matches!(value, "420" | "420jpeg" | "420mpeg2") => {}
                "I" if value == "p" => {}
                "A" | "X" => {}
                _ => return None,
            }
        }
        if !(2..=256).contains(&w)
            || !(2..=256).contains(&h)
            || w & 1 != 0
            || h & 1 != 0
            || !(1..=100_000).contains(&den)
            || rate == 0
            || rate > 60 * den
        {
            return None;
        }
        let mut rest = &data[newline + 1..];
        let mut frames = Vec::new();
        while !rest.is_empty() {
            let (frame, tail) = rest
                .strip_prefix(b"FRAME\n")?
                .split_at_checked(w * h * 3 / 2)?;
            frames.extend_from_slice(frame);
            rest = tail;
        }
        if frames.is_empty() {
            return None;
        }
        let mut v = Self {
            w,
            h,
            frames,
            rate,
            period: den * 100,
            start: timer::ticks(),
            index: 0,
            paused: false,
            rgb: alloc::vec![0;w*h*3],
        };
        v.decode();
        crate::serial::send("Y4M READY\n");
        Some(v)
    }
    fn decode(&mut self) {
        let n = self.w * self.h;
        let p = &self.frames[self.index * n * 3 / 2..];
        for (i, rgb) in self.rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let uv = n + i / self.w / 2 * (self.w / 2) + i % self.w / 2;
            let l = 298 * (i32::from(p[i]) - 16) + 128;
            let u = i32::from(p[uv]) - 128;
            let v = i32::from(p[uv + n / 4]) - 128;
            let channel = |val: i32| (val >> 8).clamp(0, 255) as u8;
            rgb.copy_from_slice(&[
                channel(l + 409 * v),
                channel(l - 100 * u - 208 * v),
                channel(l + 516 * u),
            ]);
        }
    }
    pub fn toggle(&mut self) {
        self.paused = !self.paused;
        self.start =
            timer::ticks().saturating_sub((self.index as u64 * self.period).div_ceil(self.rate));
    }
    pub fn advance(&mut self, now: u64) -> bool {
        if self.paused {
            return false;
        }
        let next = (now.saturating_sub(self.start).saturating_mul(self.rate) / self.period)
            as usize
            % (self.frames.len() / (self.w * self.h * 3 / 2));
        if next == self.index {
            return false;
        }
        self.index = next;
        self.decode();
        true
    }
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect) {
        let w = r.w.min(r.h * self.w as i32 / self.h as i32).max(1);
        let h = (w * self.h as i32 / self.w as i32).max(1);
        c.round(r, 0, 0, 255);
        super::theme::cover(
            c,
            Rect::new(r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, w, h),
            self.w,
            self.h,
            &self.rgb,
        );
    }
}
