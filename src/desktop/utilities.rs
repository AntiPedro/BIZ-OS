use crate::{
    graphics::canvas::Canvas,
    keyboard::Key,
    vfs::{RamFs, Vfs, FILE_BYTES as LIMIT, ROOT},
};
use alloc::{format, string::String, vec::Vec};

#[derive(Default)]
pub(super) struct Utilities {
    pub draft: String,
    pub reminders: Vec<(String, bool)>,
    pub selected: usize,
    pub archive_row: usize,
    pub capture: bool,
}
impl Utilities {
    pub fn edit(&mut self, key: Key) {
        match key {
            Key::Text(ch) if self.draft.chars().count() < 44 => self.draft.push(ch),
            Key::Backspace => {
                self.draft.pop();
            }
            Key::Enter if !self.draft.trim().is_empty() && self.reminders.len() < 10 => {
                self.selected = self.reminders.len();
                self.reminders
                    .push((core::mem::take(&mut self.draft), false));
                crate::serial::send("REMINDER ADDED\n");
            }
            Key::Enter if self.draft.is_empty() => {
                if let Some(item) = self.reminders.get_mut(self.selected) {
                    item.1 = !item.1;
                    crate::serial::send("REMINDER TOGGLED\n");
                }
            }
            Key::Delete if self.selected < self.reminders.len() => {
                self.reminders.remove(self.selected);
                self.selected = self.selected.saturating_sub(1);
            }
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down => {
                self.selected = (self.selected + 1).min(self.reminders.len().saturating_sub(1))
            }
            _ => {}
        }
    }
}
// A new file only. Never overwrite an existing document or extract a path.
pub(super) fn save(fs: &mut RamFs, name: &str, data: &[u8]) -> Option<()> {
    if data.len() > LIMIT {
        return None;
    }
    let id = fs.create(ROOT, name, false).ok()?;
    if fs.open(id, true).and_then(|h| fs.write(h, data)).is_err() {
        let _ = fs.remove(id);
        return None;
    }
    Some(())
}
pub(super) fn capture(c: &Canvas<'_>, fs: &mut RamFs) -> String {
    // Preserve the physical screen aspect ratio within the file budget.
    let (sw, sh) = c.screen.dimensions();
    let w = (180 * sw / sh).clamp(1, 320);
    let h = (w * sh / sw).clamp(1, 180);
    let mut data = format!("P6\n{w} {h}\n255\n").into_bytes();
    data.reserve_exact(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let mut rgb = [0u32; 3];
            for j in 0..4 {
                for i in 0..4 {
                    let p = c
                        .sample_view((x * 8 + 2 * i + 1, 8 * w), (y * 8 + 2 * j + 1, 8 * h))
                        .to_be_bytes();
                    for (sum, channel) in rgb.iter_mut().zip(&p[1..]) {
                        *sum += u32::from(*channel);
                    }
                }
            }
            data.extend(rgb.map(|s| (s / 16) as u8));
        }
    }
    let name = format!("ekran-{}.ppm", crate::timer::ticks());
    if save(fs, &name, &data).is_some() {
        crate::serial::send("CAPTURE SAVED\n");
        name
    } else {
        "Görüntü kaydedilemedi".into()
    }
}
fn unpack(data: &[u8]) -> Option<Vec<u8>> {
    let body = data.strip_prefix(b"BZR1")?;
    let mut result = Vec::new();
    let (pairs, remainder) = body.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    for pair in pairs {
        let len = result.len() + pair[0] as usize;
        if pair[0] == 0 || len > LIMIT {
            return None;
        }
        result.resize(len, pair[1]);
    }
    Some(result)
}
fn pack(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = b"BZR1".to_vec();
    let mut rest = data;
    while let Some(&first) = rest.first() {
        let run = rest.iter().take(255).take_while(|&&v| v == first).count();
        if out.len() + 2 > LIMIT {
            return None;
        }
        out.extend([run as u8, first]);
        rest = &rest[run..];
    }
    Some(out)
}
pub(super) fn archive(fs: &mut RamFs, selected: usize) -> Option<String> {
    let e = fs.list(ROOT).filter(|e| !e.directory).nth(selected)?;
    let data = fs.read(fs.open(e.id, false).ok()?).ok()?;
    let (name, output) = if let Some(base) = e.name.strip_suffix(".bzr") {
        (format!("açık-{base}"), unpack(data)?)
    } else {
        (format!("{}.bzr", e.name), pack(data)?)
    };
    save(fs, &name, &output)?;
    Some(name)
}
#[cfg(feature = "scheduler-tests")]
pub(super) fn check() {
    let data = [87; 1000];
    assert_eq!(unpack(&pack(&data).unwrap()).unwrap(), data);
    assert!(unpack(b"BZR1x").is_none());
    assert!(unpack(b"BZR1\x00a").is_none());
    assert!(unpack(&[&b"BZR1"[..], &[255; 1600][..]].concat()).is_none());
    crate::serial::send("ARCHIVE CHECK OK\n");
}
