use super::*;
use alloc::vec::Vec;
struct Node {
    entry: Entry,
    bytes: Vec<u8>,
}
#[derive(Default)]
pub struct RamFs {
    nodes: Vec<Node>,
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
        };
        if id == ROOT {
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
        self.validate(parent, name, ROOT)?;
        if self.nodes.len() >= MAX {
            return Err(Error::Full);
        }
        // IDs never alias stale handles, even across RAM volumes.
        use core::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let id = Id(NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .map_err(|_| Error::Full)?);
        self.nodes.push(Node {
            entry: Entry {
                id,
                parent,
                name: name.into(),
                directory,
                writable: true,
            },
            bytes: Vec::new(),
        });
        log(if directory { "MKDIR" } else { "CREATE" }, id);
        Ok(id)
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
        self.nodes[i].entry.writable = !readonly;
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
        if !h.writable || !self.nodes[i].entry.writable {
            return Err(Error::Denied);
        }
        if data.len() > LIMIT {
            return Err(Error::Full);
        }
        let target = &mut self.nodes[i].bytes;
        target
            .try_reserve(data.len().saturating_sub(target.len()))
            .map_err(|_| Error::Full)?;
        target.clear();
        target.extend_from_slice(data);
        log("WRITE", h.id);
        Ok(())
    }
}
