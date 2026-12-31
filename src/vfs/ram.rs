use super::*;
use alloc::vec::Vec;
struct Node {
    entry: Entry,
    bytes: Vec<u8>,
}
#[derive(Default)]
pub struct RamFs {
    nodes: Vec<Node>,
    trash: Vec<(Id, Id)>,
}
impl RamFs {
    fn index(&self, id: Id) -> Result<usize> {
        self.nodes
            .iter()
            .position(|n| n.entry.id == id)
            .ok_or(Error::Missing)
    }
    fn validate(&self, parent: Id, name: &str, except: Id) -> Result<()> {
        if name.trim() != name
            || matches!(name, "" | "." | "..")
            || name.len() > 40
            || name
                .chars()
                .any(|c| c.is_control() || matches!(c, '/' | '\\'))
        {
            return Err(Error::Invalid);
        }
        if parent != ROOT {
            let dir = self.stat(parent)?;
            if !dir.directory {
                return Err(Error::NotDirectory);
            }
            if !dir.writable {
                return Err(Error::Denied);
            }
        }
        if self.list(parent).any(|e| e.name == name && e.id != except) {
            return Err(Error::Exists);
        }
        Ok(())
    }
}
impl Vfs for RamFs {
    fn stat(&self, id: Id) -> Result<&Entry> {
        static ROOT_ENTRY: Entry = Entry {
            id: ROOT,
            parent: ROOT,
            name: String::new(),
            directory: true,
            writable: true,
            epoch: 0,
        };
        if id == ROOT || id == BIN {
            return Ok(&ROOT_ENTRY);
        }
        Ok(&self.nodes[self.index(id)?].entry)
    }
    fn list(&self, parent: Id) -> impl Iterator<Item = &Entry> {
        self.nodes
            .iter()
            .map(|n| &n.entry)
            .filter(move |e| e.parent == parent)
    }
    fn create(&mut self, parent: Id, name: &str, directory: bool) -> Result<Id> {
        if parent == BIN {
            return Err(Error::Denied);
        }
        self.validate(parent, name, ROOT)?;
        self.allocate(parent, name, directory)
    }
    fn rename(&mut self, id: Id, name: &str) -> Result<()> {
        let i = self.index(id)?;
        let e = &self.nodes[i].entry;
        if !e.writable {
            return Err(Error::Denied);
        }
        self.validate(e.parent, name, id)?;
        self.nodes[i].entry.name = name.into();
        log("RENAME", id);
        Ok(())
    }
    fn remove(&mut self, id: Id) -> Result<()> {
        let i = self.index(id)?;
        let e = &self.nodes[i].entry;
        if !e.writable || (e.parent != ROOT && !self.stat(e.parent)?.writable) {
            return Err(Error::Denied);
        }
        if self.list(id).next().is_some() {
            return Err(Error::NotEmpty);
        }
        self.nodes.remove(i);
        log("DELETE", id);
        Ok(())
    }
    fn protect(&mut self, id: Id, readonly: bool) -> Result<()> {
        let i = self.index(id)?;
        let entry = &mut self.nodes[i].entry;
        if readonly && entry.writable {
            entry.epoch = entry.epoch.checked_add(1).ok_or(Error::Denied)?;
        }
        entry.writable = !readonly;
        log("PROTECT", id);
        Ok(())
    }
    fn read(&self, h: Handle) -> Result<&[u8]> {
        let i = self.index(h.id)?;
        log("READ", h.id);
        Ok(&self.nodes[i].bytes)
    }
    fn write(&mut self, h: Handle, data: &[u8]) -> Result<()> {
        let i = self.index(h.id)?;
        if h.epoch != self.nodes[i].entry.epoch || !h.writable || !self.nodes[i].entry.writable {
            return Err(Error::Denied);
        }
        if data.len() > FILE_BYTES || self.total() - self.nodes[i].bytes.len() + data.len() > QUOTA
        {
            return Err(Error::Full);
        }
        let target = &mut self.nodes[i].bytes;
        if target.capacity() > 65536 && data.len() < target.capacity() / 4 {
            let mut replacement = Vec::new();
            replacement
                .try_reserve_exact(data.len())
                .map_err(|_| Error::Full)?;
            replacement.extend_from_slice(data);
            *target = replacement;
            log("WRITE", h.id);
            return Ok(());
        }
        target
            .try_reserve_exact(data.len().saturating_sub(target.len()))
            .map_err(|_| Error::Full)?;
        target.clear();
        target.extend_from_slice(data);
        log("WRITE", h.id);
        Ok(())
    }
}

impl RamFs {
    fn allocate(&mut self, parent: Id, name: &str, directory: bool) -> Result<Id> {
        if self.nodes.len() >= MAX {
            return Err(Error::Full);
        }
        // IDs never alias stale handles, even across RAM volumes.
        use core::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let id = Id(NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                v.checked_add(1).filter(|n| *n != u32::MAX)
            })
            .map_err(|_| Error::Full)?);
        self.nodes.push(Node {
            entry: Entry {
                id,
                parent,
                name: name.into(),
                directory,
                writable: true,
                epoch: 0,
            },
            bytes: Vec::new(),
        });
        log(if directory { "MKDIR" } else { "CREATE" }, id);
        Ok(id)
    }
    pub(crate) fn import_trash(&mut self, name: &str, dir: bool) -> Result<Id> {
        // BIN may contain repeated names from distinct directories.
        let existing = self
            .list(ROOT)
            .find(|e| e.name == name)
            .map_or(ROOT, |e| e.id);
        self.validate(ROOT, name, existing)?;
        let id = self.allocate(BIN, name, dir)?;
        self.trash.push((id, ROOT));
        Ok(id)
    }
    // Include discarded nodes because restore also reconstructs the trash.
    pub fn snapshot_sectors(&self) -> usize {
        self.nodes
            .iter()
            .map(|n| 1 + n.bytes.len().div_ceil(512))
            .sum()
    }
    pub fn total(&self) -> usize {
        self.nodes.iter().map(|n| n.bytes.len()).sum()
    }
    pub fn size(&self, id: Id) -> usize {
        self.nodes
            .iter()
            .find(|n| n.entry.id == id)
            .map_or(0, |n| n.bytes.len())
    }
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.nodes
            .iter()
            .map(|n| &n.entry)
            .filter(|e| !self.inside(e.id, BIN))
    }
    pub fn inside(&self, mut id: Id, ancestor: Id) -> bool {
        while id != ancestor {
            if id == ROOT || id == BIN {
                return false;
            }
            let Ok(e) = self.stat(id) else {
                return false;
            };
            id = e.parent;
        }
        true
    }
    pub fn transfer(&mut self, ids: &[Id], dest: Id, copy: bool) -> Result<Vec<Id>> {
        if ids.is_empty() || self.inside(dest, BIN) {
            return Err(Error::Invalid);
        }
        for (i, &id) in ids.iter().enumerate() {
            let e = self.stat(id)?;
            if self.inside(dest, id)
                || self.inside(id, BIN)
                || !copy && (!e.writable || !self.stat(e.parent)?.writable)
            {
                return Err(Error::Denied);
            }
            if ids[..i].iter().any(|&other| {
                self.inside(id, other)
                    || self.inside(other, id)
                    || self.stat(other).is_ok_and(|a| a.name == e.name)
            }) {
                return Err(Error::Invalid);
            }
            if !self.stat(dest)?.writable {
                return Err(Error::Denied);
            }
            if !copy || e.parent != dest {
                self.validate(dest, &e.name, ROOT)?;
            }
        }
        let mut out = Vec::new();
        if copy {
            let base = self.nodes.len();
            let mut plan = Vec::new();
            for n in &self.nodes {
                if ids.iter().any(|&id| self.inside(n.entry.id, id)) {
                    plan.push(n.entry.id);
                }
            }
            if base + plan.len() > MAX
                || self.total() + plan.iter().map(|id| self.size(*id)).sum::<usize>() > QUOTA
            {
                return Err(Error::Full);
            }
            let mut made = Vec::new();
            for _ in 0..=MAX {
                let mut pending = false;
                for &id in &plan {
                    if made.iter().any(|&(s, _)| s == id) {
                        continue;
                    }
                    let e = self.stat(id)?;
                    let parent = if ids.contains(&id) {
                        dest
                    } else if let Some(&(_, p)) = made.iter().find(|&&(s, _)| s == e.parent) {
                        p
                    } else {
                        pending = true;
                        continue;
                    };
                    let mut name = e.name.clone();
                    let directory = e.directory;
                    if self.list(parent).any(|v| v.name == name) {
                        let (stem, ext) = name
                            .rsplit_once('.')
                            .map_or((name.as_str(), ""), |(s, _)| (s, &name[s.len()..]));
                        name = (1..=MAX)
                            .map(|i| alloc::format!("{stem} ({i}){ext}"))
                            .find(|n| !self.list(parent).any(|v| &v.name == n))
                            .unwrap_or_default();
                    }
                    let result = self.create(parent, &name, directory).and_then(|new| {
                        if !directory {
                            let h = self.open(new, true)?;
                            let data = self.read(self.open(id, false)?)?.to_vec();
                            self.write(h, &data)?;
                        }
                        Ok(new)
                    });
                    match result {
                        Ok(new) => {
                            made.push((id, new));
                            if ids.contains(&id) {
                                out.push(new);
                            }
                        }
                        Err(e) => {
                            self.nodes.truncate(base);
                            return Err(e);
                        }
                    }
                }
                if !pending {
                    return Ok(out);
                }
            }
            self.nodes.truncate(base);
            return Err(Error::Invalid);
        }
        for &id in ids {
            let i = self.index(id)?;
            self.nodes[i].entry.parent = dest;
            log("MOVE", id);
            out.push(id);
        }
        Ok(out)
    }
    pub fn discard(&mut self, ids: &[Id]) -> Result<()> {
        for (i, &id) in ids.iter().enumerate() {
            let e = self.stat(id)?;
            if id == ROOT
                || self.inside(id, BIN)
                || !e.writable
                || !self.stat(e.parent)?.writable
                || ids[..i].contains(&id)
            {
                return Err(Error::Denied);
            }
        }
        for &id in ids {
            let i = self.index(id)?;
            let e = &mut self.nodes[i].entry;
            self.trash.push((id, e.parent));
            e.parent = BIN;
            log("TRASH", id);
        }
        Ok(())
    }
    pub(crate) fn discarded(&self) -> &[(Id, Id)] {
        &self.trash
    }
    // Reconnect only entries created in the temporary restore volume.
    pub(crate) fn reconnect(&mut self, links: Vec<(Id, Id)>) -> Result<()> {
        if links.len() != self.trash.len() {
            return Err(Error::Invalid);
        }
        for (index, &(id, parent)) in links.iter().enumerate() {
            if !self.stat(parent)?.directory
                || self.inside(parent, id)
                || self.stat(id)?.parent != BIN
                || links[..index].iter().any(|e| e.0 == id)
            {
                return Err(Error::Invalid);
            }
        }
        self.trash = links;
        Ok(())
    }
    pub fn restore(&mut self, id: Option<Id>) -> Result<Id> {
        let i = self
            .trash
            .iter()
            .rposition(|&(v, _)| id.is_none_or(|k| k == v))
            .ok_or(Error::Missing)?;
        let (item, parent) = self.trash[i];
        if self.inside(parent, BIN) {
            return Err(Error::Denied);
        }
        self.validate(parent, &self.stat(item)?.name, item)?;
        let j = self.index(item)?;
        self.nodes[j].entry.parent = parent;
        self.trash.remove(i);
        log("RESTORE", item);
        Ok(item)
    }
    pub fn empty_bin(&mut self) {
        let ids: Vec<_> = self
            .nodes
            .iter()
            .filter(|n| self.inside(n.entry.id, BIN))
            .map(|n| n.entry.id)
            .collect();
        self.nodes.retain(|n| !ids.contains(&n.entry.id));
        self.trash.clear();
        log("EMPTY", BIN);
    }
}
