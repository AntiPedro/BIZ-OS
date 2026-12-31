//! Dual snapshots inside two preallocated files on a fixed FAT32 image.
mod virtio;
use crate::{
    memory::Frames,
    vfs::{Id, RamFs, Vfs, LIMIT, MAX, ROOT},
};
use alloc::{vec, vec::Vec};
#[derive(Debug)]
enum Fault {
    Device,
    Timeout,
    Io,
    Format,
}
type Result<T> = core::result::Result<T, Fault>;
impl From<crate::vfs::Error> for Fault {
    fn from(_: crate::vfs::Error) -> Self {
        Self::Format
    }
}
trait Block {
    fn read(&mut self, sector: u64) -> Result<[u8; 512]>;
    fn write(&mut self, sector: u64, data: [u8; 512]) -> Result<()>;
    fn flush(&mut self) -> Result<()>;
}
const MAGIC: &[u8; 8] = b"BIZFS015";
// Detect torn data as well as torn metadata before accepting a generation.
fn extend(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    crc
}
#[derive(Default)]
pub struct Layout {
    pub prefs: [u8; 16],
    pub positions: Vec<(Id, i32, i32)>,
    pub apps: [Option<(i32, i32)>; 2],
    pub wall: Option<(usize, usize, Vec<u8>)>,
}
fn checkpoint(
    disk: &mut impl Block,
    fs: &RamFs,
    layout: &Layout,
    mut header: [u8; 512],
) -> Result<()> {
    // Commit only after the inactive slot has been invalidated.
    if disk.read(0)? != [0; 512] {
        return Err(Fault::Format);
    }
    let mut dirs = vec![(crate::vfs::BIN, 255u8), (ROOT, 0u8)];
    let mut ids = vec![ROOT];
    header[9] = 2;
    let mut cursor = 1u64;
    let mut count = 0u8;
    let mut crc = u32::MAX;
    while let Some((dir, parent)) = dirs.pop() {
        for entry in fs.list(dir) {
            if usize::from(count) >= MAX {
                return Err(Fault::Format);
            }
            let sector = cursor;
            cursor += 1 + fs.size(entry.id).div_ceil(512) as u64;
            if cursor > 433 {
                return Err(Fault::Format);
            }
            count += 1;
            let mut meta = [0; 512];
            ids.push(entry.id);
            if let Some(&(_, x, y)) = layout.positions.iter().find(|p| p.0 == entry.id) {
                meta[48] = 1;
                meta[49..53].copy_from_slice(&x.to_le_bytes());
                meta[53..57].copy_from_slice(&y.to_le_bytes());
            }
            meta[0] = parent;
            meta[1] = u8::from(entry.directory);
            meta[2] = u8::from(entry.writable);
            meta[3] = entry.name.len() as u8;
            meta[8..8 + entry.name.len()].copy_from_slice(entry.name.as_bytes());
            if entry.directory {
                dirs.push((entry.id, count))
            } else {
                let data = fs.read(fs.open(entry.id, false)?)?;
                crc = extend(crc, data);
                meta[4..8].copy_from_slice(&(data.len() as u32).to_le_bytes());
                for (i, chunk) in data.chunks(512).enumerate() {
                    let mut block = [0; 512];
                    block[..chunk.len()].copy_from_slice(chunk);
                    disk.write(sector + 1 + i as u64, block)?;
                }
            }
            crc = extend(crc, &meta);
            disk.write(sector, meta)?;
        }
    }
    // The first 433 sectors contain nodes. Extra data participates in the same CRC.
    let mut extra = [0; 512];
    for (i, &(item, parent)) in fs.discarded().iter().enumerate() {
        extra[2 * i] = ids.iter().position(|id| *id == item).ok_or(Fault::Format)? as u8;
        extra[2 * i + 1] = ids.iter().position(|id| *id == parent).unwrap_or(0) as u8;
    }
    for (i, pos) in layout.apps.iter().enumerate() {
        if let Some((x, y)) = pos {
            let j = 100 + i * 9;
            extra[j] = 1;
            extra[j + 1..j + 5].copy_from_slice(&x.to_le_bytes());
            extra[j + 5..j + 9].copy_from_slice(&y.to_le_bytes());
        }
    }
    if let Some((w, h, pixels)) = &layout.wall {
        if pixels.len() > LIMIT {
            return Err(Fault::Format);
        }
        extra[120..124].copy_from_slice(&(*w as u32).to_le_bytes());
        extra[124..128].copy_from_slice(&(*h as u32).to_le_bytes());
        for (i, part) in pixels.chunks(512).enumerate() {
            let mut block = [0; 512];
            block[..part.len()].copy_from_slice(part);
            disk.write(434 + i as u64, block)?;
        }
        crc = extend(crc, pixels);
    }
    disk.write(433, extra)?;
    crc = extend(crc, &extra);
    disk.flush()?;

    header[..8].copy_from_slice(MAGIC);
    header[8] = count;
    let digest = extend(crc, &header[..40]);
    header[40..44].copy_from_slice(&digest.to_le_bytes());
    disk.write(0, header)?;
    disk.flush()
}
fn restore(disk: &mut impl Block) -> Result<(RamFs, Layout)> {
    let mut layout = Layout::default();
    let header = disk.read(0)?;
    if &header[..8] != MAGIC || header[9] > 2 || usize::from(header[8]) > MAX {
        return Err(Fault::Format);
    }
    let mut fs = RamFs::default();
    let mut crc = u32::MAX;
    let mut ids: Vec<Id> = vec![ROOT];
    let mut locked = Vec::new();
    let mut cursor = 1u64;
    for i in 0..header[8] {
        let sector = if header[9] == 2 {
            cursor
        } else {
            1 + u64::from(i) * 9
        };
        if sector >= 433 {
            return Err(Fault::Format);
        }
        let m = disk.read(sector)?;

        let len = if header[9] == 2 {
            word(&m, 4) as usize
        } else {
            usize::from(u16::from_le_bytes([m[4], m[5]]))
        };
        cursor = sector + 1 + len.div_ceil(512) as u64;
        if cursor > 433 || (header[9] < 2 && len > LIMIT) {
            return Err(Fault::Format);
        }
        if m[1] > 1
            || m[2] > 1
            || m[3] > 40
            || len > crate::vfs::FILE_BYTES
            || (m[1] == 1 && len != 0)
        {
            return Err(Fault::Format);
        }
        let name = core::str::from_utf8(&m[8..8 + usize::from(m[3])]).map_err(|_| Fault::Format)?;
        let id = if m[0] == 255 && header[9] >= 1 {
            fs.import_trash(name, m[1] == 1)?
        } else {
            let parent = *ids.get(usize::from(m[0])).ok_or(Fault::Format)?;
            fs.create(parent, name, m[1] == 1)?
        };
        if m[48] == 1 {
            layout.positions.push((
                id,
                word(&m, 49).min(8192) as i32,
                word(&m, 53).min(8192) as i32,
            ));
        }
        ids.push(id);
        if m[2] == 0 {
            locked.push(id)
        }
        if len > 0 {
            let mut data = vec![0; len];
            for (j, chunk) in data.chunks_mut(512).enumerate() {
                let block = disk.read(sector + 1 + j as u64)?;
                chunk.copy_from_slice(&block[..chunk.len()]);
            }
            crc = extend(crc, &data);
            fs.write(fs.open(id, true)?, &data)?;
        }
        crc = extend(crc, &m);
    }
    if header[9] >= 1 {
        let extra = disk.read(433)?;
        let mut links = Vec::new();
        for i in 0..fs.discarded().len() {
            let item = *ids.get(extra[2 * i] as usize).ok_or(Fault::Format)?;
            let parent = *ids.get(extra[2 * i + 1] as usize).ok_or(Fault::Format)?;
            links.push((item, parent));
        }
        fs.reconnect(links)?;
        for (i, pos) in layout.apps.iter_mut().enumerate() {
            let j = 100 + 9 * i;
            if extra[j] == 1 {
                *pos = Some((
                    word(&extra, j + 1).min(8192) as i32,
                    word(&extra, j + 5).min(8192) as i32,
                ))
            }
        }
        let w = word(&extra, 120) as usize;
        let h = word(&extra, 124) as usize;
        if w > 0 || h > 0 {
            let len = w
                .checked_mul(h)
                .and_then(|n| n.checked_mul(3))
                .filter(|n| (1..=LIMIT).contains(n))
                .ok_or(Fault::Format)?;
            let mut data = vec![0; len];
            for (i, part) in data.chunks_mut(512).enumerate() {
                part.copy_from_slice(&disk.read(434 + i as u64)?[..part.len()]);
            }
            crc = extend(crc, &data);
            layout.wall = Some((w, h, data));
        }
        crc = extend(crc, &extra);
    }
    if extend(crc, &header[..40]) != word(&header, 40) {
        return Err(Fault::Format);
    }
    for id in locked {
        fs.protect(id, true)?
    }
    layout.prefs.copy_from_slice(&header[24..40]);
    Ok((fs, layout))
}

const FIRST: u64 = 16424;
struct Slot<'a>(&'a mut virtio::Disk, u64);
impl Block for Slot<'_> {
    fn read(&mut self, n: u64) -> Result<[u8; 512]> {
        if n >= 512 {
            return Err(Fault::Format);
        }
        self.0.read(self.1 + n)
    }
    fn write(&mut self, n: u64, b: [u8; 512]) -> Result<()> {
        if n >= 512 {
            return Err(Fault::Format);
        }
        self.0.write(self.1 + n, b)
    }
    fn flush(&mut self) -> Result<()> {
        self.0.flush()
    }
}
pub struct Volume {
    disk: virtio::Disk,
    seq: u64,
}
fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
impl Volume {
    fn mount(frames: &mut Frames) -> Result<Self> {
        let mut disk = virtio::Disk::attach(frames)?;
        let boot = disk.read(0)?;
        if boot[510..] != [85, 170]
            || boot[11..17] != [0, 2, 8, 32, 0, 2]
            || word(&boot, 32) != 8388608
            || word(&boot, 36) != 8192
            || word(&boot, 44) != 2
            || &disk.read(31)?[..16] != b"BIZOS-CI-SCRATCH"
        {
            return Err(Fault::Format);
        }
        let root = disk.read(FIRST - 8)?;
        for (i, name) in [b"DESK0   BIZ", b"DESK1   BIZ"].iter().enumerate() {
            let e = &root[i * 32..][..32];
            if &e[..11] != *name
                || e[11] != 32
                || e[20..22] != [0, 0]
                || e[26..28] != [3 + 64 * i as u8, 0]
                || word(e, 28) != 262144
            {
                return Err(Fault::Format);
            }
        }
        for table in [32, 8224] {
            for j in 0..2 {
                let fat = disk.read(table + j)?;
                for k in 0..128 {
                    let cluster = j as usize * 128 + k;
                    if (2..=130).contains(&cluster) {
                        let expected = if matches!(cluster, 2 | 66 | 130) {
                            0xfffffff
                        } else {
                            cluster as u32 + 1
                        };
                        if word(&fat, k * 4) != expected {
                            return Err(Fault::Format);
                        }
                    }
                }
            }
        }
        Ok(Self { disk, seq: 0 })
    }
    fn slot(&mut self, i: u64) -> Slot<'_> {
        Slot(&mut self.disk, FIRST + 512 * (i % 2))
    }
    fn load(&mut self) -> Result<Option<(RamFs, Layout)>> {
        let mut result = None;
        let mut occupied = false;
        for i in 0..2 {
            let head = self.slot(i).read(0)?;
            if head == [0; 512] {
                continue;
            }
            occupied = true;
            let mut raw = [0; 8];
            raw.copy_from_slice(&head[16..24]);
            let seq = u64::from_le_bytes(raw);
            if seq <= self.seq || seq % 2 != i || &head[..8] != MAGIC {
                continue;
            }
            if let Ok(fs) = restore(&mut self.slot(i)) {
                self.seq = seq;
                result = Some(fs);
            }
        }
        if occupied && result.is_none() {
            return Err(Fault::Format);
        }
        Ok(result)
    }
    pub fn save(&mut self, fs: &RamFs, layout: Layout) -> bool {
        // Refuse an oversized image before touching either generation.
        if fs.snapshot_sectors() > 432 {
            crate::serial::send("SNAPSHOT FULL\n");
            return false;
        }
        let Some(next) = self.seq.checked_add(1) else {
            return false;
        };
        let mut head = [0; 512];
        head[16..24].copy_from_slice(&next.to_le_bytes());
        head[24..40].copy_from_slice(&layout.prefs);
        let mut slot = self.slot(next);
        if slot
            .write(0, [0; 512])
            .and_then(|_| slot.flush())
            .and_then(|_| checkpoint(&mut slot, fs, &layout, head))
            // Validate the new generation from disk before retiring the old one.
            .and_then(|_| restore(&mut slot))
            .and_then(|_| {
                if slot.read(0)?[16..24] == next.to_le_bytes() {
                    Ok(())
                } else {
                    Err(Fault::Format)
                }
            })
            .is_err()
        {
            return false;
        }
        self.seq = next;
        true
    }
    pub fn open(frames: &mut Frames, fs: &mut RamFs, prefs: &mut Layout) -> Option<Self> {
        let mut v = Self::mount(frames).ok()?;
        if let Some((saved, settings)) = v.load().ok()? {
            *fs = saved;
            *prefs = settings;
            crate::serial::send("DISK REOPEN\n");
        }
        crate::serial::send("FAT32 VOLUME READY\n");
        Some(v)
    }
}

#[cfg(feature = "disk-tests")]
pub fn check() {
    struct Scratch(Vec<(u64, [u8; 512])>);
    impl Block for Scratch {
        fn read(&mut self, n: u64) -> Result<[u8; 512]> {
            if n >= 512 {
                return Err(Fault::Io);
            }
            Ok(self
                .0
                .iter()
                .rev()
                .find(|e| e.0 == n)
                .map_or([0; 512], |e| e.1))
        }
        fn write(&mut self, n: u64, data: [u8; 512]) -> Result<()> {
            if n >= 512 {
                return Err(Fault::Io);
            }
            self.0.push((n, data));
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }
    let mut disk = Scratch(Vec::new());
    let mut fs = RamFs::default();
    let dir = fs.create(ROOT, "dir", true).unwrap();
    let a = fs.create(ROOT, "same", false).unwrap();
    let b = fs.create(dir, "same", false).unwrap();
    let large = vec![0x5a; 100_001];
    fs.write(fs.open(a, true).unwrap(), &large).unwrap();
    fs.discard(&[b, a]).unwrap();
    assert_eq!(fs.snapshot_sectors(), 3 + large.len().div_ceil(512));
    let layout = Layout {
        positions: vec![(dir, 42, 71)],
        apps: [Some((12, 34)), None],
        wall: Some((1, 1, vec![21, 43, 65])),
        ..Default::default()
    };
    checkpoint(&mut disk, &fs, &layout, [0; 512]).unwrap();
    let (mut restored, settings) = restore(&mut disk).unwrap();
    let new_dir = restored.list(ROOT).next().unwrap().id;
    assert_eq!(settings.positions, [(new_dir, 42, 71)]);
    assert_eq!(settings.apps, layout.apps);
    assert_eq!(settings.wall, layout.wall);
    let first = restored.restore(None).unwrap();
    assert_eq!(restored.stat(first).unwrap().parent, ROOT);
    assert_eq!(
        restored.read(restored.open(first, false).unwrap()).unwrap(),
        large
    );
    crate::serial::send("PACKED SNAPSHOT OK\n");
    let second = restored.restore(None).unwrap();
    assert_eq!(restored.stat(second).unwrap().parent, new_dir);
    let mut corrupted = disk.read(434).unwrap();
    corrupted[0] ^= 1;
    disk.write(434, corrupted).unwrap();
    assert!(restore(&mut disk).is_err());
    crate::serial::send("LAYOUT RECOVERY OK\n");
}
