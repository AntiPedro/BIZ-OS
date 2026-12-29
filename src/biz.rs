//! Bız OS v1 flat executable format and boot-module admission policy.
use crate::vfs::{Id, RamFs, Vfs, LIMIT, ROOT};
use core::{fmt::Write, ptr};

const HEADER: usize = 20;
type Result<T> = core::result::Result<T, &'static str>;
pub struct Image<'a> {
    code: &'a [u8],
    entry: usize,
}
impl Image<'_> {
    pub fn code(&self) -> &[u8] {
        self.code
    }
    pub fn entry(&self) -> usize {
        self.entry
    }
}

fn parse(bytes: &[u8]) -> Result<Image<'_>> {
    if !(HEADER + 1..=LIMIT).contains(&bytes.len()) {
        return Err("Invalid .biz size");
    }
    if &bytes[..4] != b"BIZ!" {
        return Err("Invalid .biz magic");
    }
    if bytes[4..8] != [1, 1, 1, 0] {
        return Err("Unsupported .biz header");
    }
    let word = |n: usize| u32::from_le_bytes([bytes[n], bytes[n + 1], bytes[n + 2], bytes[n + 3]]);
    let code = &bytes[HEADER..];
    let entry = word(12) as usize;
    if word(8) as usize != code.len() || entry >= code.len() {
        return Err("Invalid .biz layout");
    }
    if checksum(&bytes[..16], code) != word(16) {
        return Err("Invalid .biz CRC");
    }
    Ok(Image { code, entry })
}

fn checksum(header: &[u8], code: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in header.iter().chain(code) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb8_8320 } else { 0 };
        }
    }
    !crc
}

// Limine base revision 3, module request revision 0. Only prefix fields used.
#[used]
#[link_section = ".requests"]
static mut MODULES: [u64; 6] = [
    0xc7b1dd30df4c8b88,
    0x0a82e883a194f07b,
    0x3e7e279702be32af,
    0xca1c4f3bd1280cee,
    0,
    0,
];
#[repr(C)]
struct Response {
    revision: u64,
    count: usize,
    files: *const *const File,
}
#[repr(C)]
struct File {
    revision: u64,
    address: *const u8,
    size: usize,
    path: *const core::ffi::c_char,
}

fn resources() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    // SAFETY: the trusted bootloader supplies permanent response records,
    // NUL-terminated paths and reserved module bytes. The allocator never reclaims them.
    unsafe {
        let response = (ptr::addr_of!(MODULES[5]).read_volatile() as *const Response).as_ref();
        response
            .into_iter()
            .filter(|r| !r.files.is_null() && r.count <= crate::vfs::MAX)
            .flat_map(|r| {
                (0..r.count).filter_map(move |i| {
                    let f = (*r.files.add(i)).as_ref()?;
                    if f.address.is_null() || f.path.is_null() || f.size > LIMIT {
                        return None;
                    }
                    let name = core::ffi::CStr::from_ptr(f.path)
                        .to_str()
                        .ok()?
                        .rsplit('/')
                        .next()?;
                    (name.ends_with(".biz") || name.ends_with(".wav") || name.ends_with(".y4m"))
                        .then(|| (name, core::slice::from_raw_parts(f.address, f.size)))
                })
            })
    }
}

pub(crate) fn modules() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    resources().filter(|(name, _)| name.ends_with(".biz"))
}

pub fn volume() -> RamFs {
    let mut fs = RamFs::default();
    for (name, bytes) in
        resources().filter(|(name, _)| name.ends_with(".wav") || name.ends_with(".y4m"))
    {
        if let Ok(id) = fs.create(ROOT, name, false) {
            if let Ok(h) = fs.open(id, true) {
                let _ = fs.write(h, bytes);
            }
        }
    }
    for (name, bytes) in modules() {
        if name == "factor.biz" {
            continue;
        }
        if parse(bytes).is_err() {
            crate::serial::send("BIZ INVALID MODULE\n");
            continue;
        }
        if let Ok(id) = fs.create(ROOT, name, false) {
            let result = fs.open(id, true).and_then(|h| fs.write(h, bytes));
            if result.is_err() {
                let _ = fs.remove(id);
                continue;
            }
            let _ = fs.protect(id, true);
            let _ = writeln!(crate::serial::Log, "BIZ MOUNT {name}");
        }
    }
    fs
}

pub fn run(fs: &impl Vfs, path: &str) -> Result<u64> {
    let mut id = ROOT;
    for name in path.strip_prefix('/').unwrap_or(path).split('/') {
        id = fs
            .list(id)
            .find(|e| e.name == name)
            .ok_or("Application not found")?
            .id;
    }
    open(fs, id)
}

pub fn open(fs: &impl Vfs, id: Id) -> Result<u64> {
    let file = fs.stat(id).map_err(|_| "Missing file")?;
    if !file.name.ends_with(".biz") {
        return Err("Expected .biz file");
    }
    let data = fs
        .open(id, false)
        .and_then(|h| fs.read(h))
        .map_err(|_| "Cannot read .biz")?;
    let image = parse(data)?;
    // CRC catches accidental damage. Only exact copies of the current
    // trusted boot modules may execute native instructions in this release.
    if !modules().any(|(_, bytes)| bytes == data) {
        return Err("Untrusted .biz");
    }
    let pid = crate::process::start_app(&image, &file.name)?;
    let _ = writeln!(crate::serial::Log, "BIZ START {} PID={pid}", file.name);
    Ok(pid)
}

#[cfg(feature = "scheduler-tests")]
pub fn check() {
    let (_, bytes) = modules()
        .find(|(name, _)| *name == "sum.biz")
        .expect("missing sum.biz module");
    assert_eq!(parse(bytes).unwrap().entry(), 2);
    for end in 0..bytes.len() {
        assert!(parse(&bytes[..end]).is_err());
    }
    assert!(parse(&[0; LIMIT + 1]).is_err());
    let mut bad = bytes.to_vec();
    for i in [0, 4, 5, 6, 7, 8, 12, 16, HEADER] {
        bad[i] ^= 0xff;
        assert!(parse(&bad).is_err());
        bad[i] ^= 0xff;
    }
    let mut fs = volume();
    assert!(run(&fs, "/missing.biz").is_err());
    let dir = fs.create(ROOT, "test", true).unwrap();
    let id = fs.create(dir, "copy.biz", false).unwrap();
    let h = fs.open(id, true).unwrap();
    bad[HEADER] ^= 1;
    let crc = checksum(&bad[..16], &bad[HEADER..]);
    bad[16..20].copy_from_slice(&crc.to_le_bytes());
    assert!(parse(&bad).is_ok());
    fs.write(h, &bad).unwrap();
    assert_eq!(run(&fs, "/test/copy.biz"), Err("Untrusted .biz"));
    crate::serial::send("BIZ VALIDATION OK\n");
}
