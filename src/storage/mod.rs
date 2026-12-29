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
fn checkpoint(disk: &mut impl Block, fs: &impl Vfs, mut header: [u8; 512]) -> Result<()> {
    // Commit only after the inactive slot has been invalidated.
    if disk.read(0)? != [0; 512] {
        return Err(Fault::Format);
    }
    let mut dirs = vec![(ROOT, 0u8)];
    let mut count = 0u8;
    let mut crc = u32::MAX;
    while let Some((dir, parent)) = dirs.pop() {
        for entry in fs.list(dir) {
            if usize::from(count) >= MAX {
                return Err(Fault::Format);
            }
            let sector = 1 + u64::from(count) * 9;
            count += 1;
            let mut meta = [0; 512];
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
                meta[4..6].copy_from_slice(&(data.len() as u16).to_le_bytes());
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
    disk.flush()?;

    header[..8].copy_from_slice(MAGIC);
    header[8] = count;
    let digest = extend(crc, &header[..40]);
    header[40..44].copy_from_slice(&digest.to_le_bytes());
    disk.write(0, header)?;
    disk.flush()
}
fn restore(disk: &mut impl Block) -> Result<RamFs> {
    let header = disk.read(0)?;
    if &header[..8] != MAGIC || usize::from(header[8]) > MAX {
        return Err(Fault::Format);
    }
    let mut fs = RamFs::default();
    let mut crc = u32::MAX;
    let mut ids: Vec<Id> = vec![ROOT];
    let mut locked = Vec::new();
    for i in 0..header[8] {
        let sector = 1 + u64::from(i) * 9;
        let m = disk.read(sector)?;
        let parent = *ids.get(usize::from(m[0])).ok_or(Fault::Format)?;
        let len = usize::from(u16::from_le_bytes([m[4], m[5]]));
        if m[1] > 1 || m[2] > 1 || m[3] > 40 || len > LIMIT || (m[1] == 1 && len != 0) {
            return Err(Fault::Format);
        }
        let name = core::str::from_utf8(&m[8..8 + usize::from(m[3])]).map_err(|_| Fault::Format)?;
        let id = fs.create(parent, name, m[1] == 1)?;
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
    if extend(crc, &header[..40]) != word(&header, 40) {
        return Err(Fault::Format);
    }
    for id in locked {
        fs.protect(id, true)?
    }
    Ok(fs)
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
    fn load(&mut self) -> Result<Option<(RamFs, [u8; 16])>> {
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
                let mut prefs = [0; 16];
                prefs.copy_from_slice(&head[24..40]);
                self.seq = seq;
                result = Some((fs, prefs));
            }
        }
        if occupied && result.is_none() {
            return Err(Fault::Format);
        }
        Ok(result)
    }
    pub fn save(&mut self, fs: &RamFs, prefs: [u8; 16]) -> bool {
        let Some(next) = self.seq.checked_add(1) else {
            return false;
        };
        let mut head = [0; 512];
        head[16..24].copy_from_slice(&next.to_le_bytes());
        head[24..40].copy_from_slice(&prefs);
        let mut slot = self.slot(next);
        if slot
            .write(0, [0; 512])
            .and_then(|_| slot.flush())
            .and_then(|_| checkpoint(&mut slot, fs, head))
            .is_err()
        {
            return false;
        }
        self.seq = next;
        true
    }
    pub fn open(frames: &mut Frames, fs: &mut RamFs, prefs: &mut [u8; 16]) -> Option<Self> {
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
