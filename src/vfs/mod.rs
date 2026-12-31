//! VFS names and capabilities are independent of the block transport.
mod ram;
use alloc::string::String;
use core::fmt::Write;
pub use ram::RamFs;
pub const BIN: Id = Id(u32::MAX);
pub const ROOT: Id = Id(0);
// Keep legacy packet and executable limits independent of storage.
pub const LIMIT: usize = 4096;
pub const FILE_BYTES: usize = 192 * 1024;
pub const QUOTA: usize = 2 * 1024 * 1024;
pub const MAX: usize = 48;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id(u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Missing,
    Exists,
    Invalid,
    Denied,
    NotEmpty,
    Full,
    NotDirectory,
    NotFile,
}
pub type Result<T> = core::result::Result<T, Error>;
#[derive(Clone, Copy)]
pub struct Handle {
    epoch: u64,
    id: Id,
    writable: bool,
}
pub struct Entry {
    epoch: u64,
    pub id: Id,
    pub parent: Id,
    pub name: String,
    pub directory: bool,
    pub writable: bool,
}
pub trait Vfs {
    fn stat(&self, id: Id) -> Result<&Entry>;
    fn list(&self, parent: Id) -> impl Iterator<Item = &Entry>;
    fn create(&mut self, parent: Id, name: &str, directory: bool) -> Result<Id>;
    fn rename(&mut self, id: Id, name: &str) -> Result<()>;
    fn remove(&mut self, id: Id) -> Result<()>;
    fn protect(&mut self, id: Id, readonly: bool) -> Result<()>;
    fn open(&self, id: Id, writable: bool) -> Result<Handle> {
        let e = self.stat(id)?;
        if e.directory {
            return Err(Error::NotFile);
        }
        if writable && !e.writable {
            return Err(Error::Denied);
        }
        Ok(Handle {
            id,
            writable,
            epoch: e.epoch,
        })
    }
    fn read(&self, h: Handle) -> Result<&[u8]>;
    fn write(&mut self, h: Handle, data: &[u8]) -> Result<()>;
    fn path(&self, mut id: Id) -> Result<String> {
        let mut path = String::new();
        while id != ROOT {
            let e = self.stat(id)?;
            path.insert_str(0, &e.name);
            path.insert(0, '/');
            id = e.parent;
        }
        if path.is_empty() {
            path.push('/')
        }
        Ok(path)
    }
}

#[cfg(feature = "disk-tests")]
pub fn check() {
    let mut fs = RamFs::default();
    let dir = fs.create(ROOT, "Türkçe", true).unwrap();
    fs.protect(dir, true).unwrap();
    assert_eq!(fs.create(dir, "blocked", false), Err(Error::Denied));
    fs.protect(dir, false).unwrap();
    let id = fs.create(dir, "a", false).unwrap();
    let h = fs.open(id, true).unwrap();
    let ro = fs.open(id, false).unwrap();
    let data = "Bız OS çğıöşü".as_bytes();
    fs.write(h, data).unwrap();
    assert_eq!(fs.write(ro, data), Err(Error::Denied));
    assert_eq!(fs.create(dir, "a", false), Err(Error::Exists));
    assert_eq!(fs.create(dir, "../", false), Err(Error::Invalid));
    assert_eq!(fs.create(id, "x", false), Err(Error::NotDirectory));
    assert_eq!(fs.remove(dir), Err(Error::NotEmpty));
    fs.rename(id, "b").unwrap();
    assert_eq!(fs.path(id).unwrap(), "/Türkçe/b");
    {
        let payload = alloc::vec![0xa5;FILE_BYTES+1];
        fs.write(h, &payload[..FILE_BYTES]).unwrap();
        assert_eq!(fs.write(h, &payload), Err(Error::Full));
        assert_eq!(fs.read(ro).unwrap(), &payload[..FILE_BYTES]);
        fs.write(h, data).unwrap();
        crate::serial::send("VFS LARGE OK\n");
    }
    fs.protect(id, true).unwrap();
    assert_eq!(fs.write(h, b"x"), Err(Error::Denied));
    assert_eq!(fs.read(ro).unwrap(), data);
    fs.protect(id, false).unwrap();
    assert_eq!(fs.write(h, data), Err(Error::Denied));
    fs.write(fs.open(id, true).unwrap(), data).unwrap();
    crate::serial::send("VFS REVOKE OK\n");
    fs.remove(id).unwrap();
    let next = fs.create(dir, "b", false).unwrap();
    assert_eq!(fs.read(h), Err(Error::Missing));
    fs.remove(next).unwrap();
    let source = fs.create(dir, "original", false).unwrap();
    fs.write(fs.open(source, true).unwrap(), data).unwrap();
    let folder = fs.transfer(&[dir], ROOT, true).unwrap()[0];
    let child = fs.list(folder).next().unwrap().id;
    assert_eq!(fs.read(fs.open(child, false).unwrap()).unwrap(), data);
    assert!(fs.transfer(&[dir], dir, false).is_err());
    assert!(fs.transfer(&[source], folder, false).is_err());
    assert_eq!(fs.stat(source).unwrap().parent, dir);
    fs.transfer(&[source], ROOT, false).unwrap();
    fs.discard(&[source, folder]).unwrap();
    assert_eq!(fs.list(BIN).count(), 2);
    assert_eq!(fs.restore(None), Ok(folder));
    assert_eq!(fs.restore(Some(source)), Ok(source));
    assert_eq!(fs.read(fs.open(source, false).unwrap()).unwrap(), data);
    fs.discard(&[source, folder]).unwrap();
    fs.empty_bin();
    assert!(fs.stat(child).is_err() && fs.stat(source).is_err());
    crate::serial::send("TRANSFER TRASH OK\n");
    fs.remove(dir).unwrap();
    assert_eq!(fs.list(ROOT).count(), 0);
    for n in 0..MAX {
        fs.create(ROOT, &alloc::format!("n{n}"), false).unwrap();
    }
    assert_eq!(fs.create(ROOT, "overflow", false), Err(Error::Full));
    crate::serial::send("VFS OK\n");
}

fn log(op: &str, id: Id) {
    let _ = writeln!(crate::serial::Log, "VFS {op} {}", id.0);
}
