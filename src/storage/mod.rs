//! CI-only checkpoint format. A FAT backend can implement its own layout
//! over Block without importing the PCI transport into the VFS.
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
const MAGIC: &[u8; 8] = b"BIZRAM06";
fn checkpoint(disk: &mut impl Block, fs: &impl Vfs) -> Result<()> {
    // First checkpoint only. Never overwrite a nonempty volume.
    if disk.read(0)? != [0; 512] {
        return Err(Fault::Format);
    }
    let mut dirs = vec![(ROOT, 0u8)];
    let mut count = 0u8;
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
                meta[4..6].copy_from_slice(&(data.len() as u16).to_le_bytes());
                for (i, chunk) in data.chunks(512).enumerate() {
                    let mut block = [0; 512];
                    block[..chunk.len()].copy_from_slice(chunk);
                    disk.write(sector + 1 + i as u64, block)?;
                }
            }
            disk.write(sector, meta)?;
        }
    }
    disk.flush()?;
    let mut header = [0; 512];
    header[..8].copy_from_slice(MAGIC);
    header[8] = count;
    disk.write(0, header)?;
    disk.flush()
}
fn restore(disk: &mut impl Block) -> Result<RamFs> {
    let header = disk.read(0)?;
    if &header[..8] != MAGIC || usize::from(header[8]) > MAX {
        return Err(Fault::Format);
    }
    let mut fs = RamFs::default();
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
            fs.write(fs.open(id, true)?, &data)?;
        }
    }
    for id in locked {
        fs.protect(id, true)?
    }
    Ok(fs)
}
fn probe(frames: &mut Frames) -> Result<()> {
    let mut disk = virtio::Disk::attach(frames)?;
    // This tag is created only on the disposable CI image, outside the volume.
    if &disk.read(16383)?[..16] != b"BIZOS-CI-SCRATCH" {
        return Err(Fault::Device);
    }
    let bytes = [0xa5; 1025];
    if disk.read(0)? == [0; 512] {
        let mut fs = RamFs::default();
        let dir = fs.create(ROOT, "test", true)?;
        let file = fs.create(dir, "data", false)?;
        fs.write(fs.open(file, true)?, &bytes)?;
        checkpoint(&mut disk, &fs)?;
        crate::serial::send("DISK COMMIT OK\n");
    } else {
        crate::serial::send("DISK REOPEN\n")
    }
    let fs = restore(&mut disk)?;
    let dir = fs
        .list(ROOT)
        .find(|e| e.name == "test")
        .ok_or(Fault::Format)?
        .id;
    let file = fs
        .list(dir)
        .find(|e| e.name == "data")
        .ok_or(Fault::Format)?
        .id;
    if fs.read(fs.open(file, false)?)? != bytes {
        return Err(Fault::Io);
    }
    if disk.read(16384).is_ok() {
        return Err(Fault::Io);
    }
    crate::serial::send("VIRTIO OK\n");
    Ok(())
}
pub fn check(frames: &mut Frames) {
    use core::fmt::Write;
    if let Err(e) = probe(frames) {
        let _ = writeln!(crate::serial::Log, "DISK ERROR {e:?}");
    }
}
