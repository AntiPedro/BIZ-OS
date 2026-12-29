//! Small utilities use the active profile's VFS, never host paths.
use crate::{
    biz,
    terminal::Terminal,
    vfs::{Id, RamFs, Vfs, ROOT},
};
use alloc::string::String;
use core::fmt::Write;

pub(crate) fn lookup(fs: &RamFs, path: &str) -> Option<Id> {
    let mut current = ROOT;
    for component in path.trim_matches('/').split('/').filter(|s| !s.is_empty()) {
        let next = fs.list(current).find(|e| e.name == component)?.id;
        current = next;
    }
    Some(current)
}
fn create(fs: &mut RamFs, path: &str, dir: bool) -> Option<Id> {
    let (base, name) = path.rsplit_once('/').unwrap_or(("", path));
    let parent = lookup(fs, base)?;
    fs.create(parent, name, dir).ok()
}
fn put(fs: &mut RamFs, path: &str, bytes: &[u8], install: bool) -> Option<()> {
    if bytes.len() > crate::vfs::LIMIT {
        return None;
    }
    let existing = lookup(fs, path);
    if install && existing.is_some() {
        return None;
    }
    let id = existing.or_else(|| create(fs, path, false))?;
    let h = fs.open(id, true).ok()?;
    fs.write(h, bytes).ok()?;
    if install {
        fs.protect(id, true).ok()?
    }
    Some(())
}

pub fn render(mut html: &str) -> String {
    let mut text = String::new();
    let mut skip: Option<&'static str> = None;
    while !html.is_empty() {
        if let Some(tail) = html.strip_prefix('<') {
            let Some((tag, rest)) = tail.split_once('>') else {
                break;
            };
            html = rest;
            let key = tag
                .split_ascii_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .to_ascii_lowercase();
            if let Some(end) = skip {
                if key == end {
                    skip = None
                }
                continue;
            }
            match key.as_str() {
                "script" => skip = Some("/script"),
                "style" => skip = Some("/style"),
                "p" | "br" | "h1" | "h2" | "li" | "/p" | "/h1" | "/h2" if !text.ends_with('\n') => {
                    text.push('\n')
                }
                "a" => {
                    if let Some((_, attr)) = tag.split_once("href=\"") {
                        if let Some((path, _)) = attr.split_once('"') {
                            if path.starts_with('/') && !path.starts_with("//") {
                                let _ = write!(text, "[{path}] ");
                            }
                        }
                    }
                }
                _ => {}
            }
        } else {
            let (chunk, tail) = html.split_at(html.find('<').unwrap_or(html.len()));
            if skip.is_none() {
                for ch in chunk.chars() {
                    if ch.is_whitespace() {
                        if !text.ends_with(' ') && !text.ends_with('\n') {
                            text.push(' ')
                        }
                    } else if !ch.is_control() {
                        text.push(ch)
                    }
                }
            }
            html = tail;
        }
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
fn calc(args: &str) -> Option<i64> {
    let mut parts = args.split_whitespace();
    let a = parts.next()?.parse::<i64>().ok()?;
    let op = parts.next()?;
    let b = parts.next()?.parse::<i64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    match op {
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "*" => a.checked_mul(b),
        "/" => a.checked_div(b),
        "%" => a.checked_rem(b),
        _ => None,
    }
}
pub fn command(out: &mut Terminal<'_>, fs: &mut RamFs, cmd: &str, args: &str) {
    let path = args.trim();
    let status = match cmd {
        "apps" => {
            for (name, data) in biz::modules() {
                let _ = writeln!(out, "{name} {} bytes", data.len());
            }
            return;
        }
        "install" => {
            if biz::modules()
                .any(|(name, bytes)| name == path && put(fs, name, bytes, true).is_some())
            {
                "Installed"
            } else {
                "Unknown or installed module"
            }
        }
        "ls" => {
            if let Some(dir) = lookup(fs, path) {
                for e in fs.list(dir) {
                    let _ = writeln!(out, "{}{}", e.name, if e.directory { "/" } else { "" });
                }
                return;
            } else {
                "Missing directory"
            }
        }
        "mkdir" => {
            if create(fs, path, true).is_some() {
                "Directory created"
            } else {
                "Cannot create directory"
            }
        }
        "write" => {
            if args
                .split_once(' ')
                .is_some_and(|(p, t)| put(fs, p, t.as_bytes(), false).is_some())
            {
                "File written"
            } else {
                "Cannot write file"
            }
        }
        "browse" if path.is_empty() => "Bız Web / browse /page.html / local HTML only",
        "browse" | "cat" => {
            if let Some(text) = lookup(fs, path)
                .and_then(|id| fs.open(id, false).ok())
                .and_then(|h| fs.read(h).ok())
                .and_then(|b| core::str::from_utf8(b).ok())
            {
                if cmd == "browse" {
                    let _ = writeln!(out, "{}", render(text));
                } else {
                    let _ = writeln!(out, "{text}");
                }
                return;
            }
            "Cannot open local text"
        }
        "calc" => {
            if let Some(value) = calc(args) {
                let _ = writeln!(out, "Result {value}");
                return;
            } else {
                "Use calc 12 + 3 (checked integers)"
            }
        }
        "beep" => {
            crate::system::beep();
            "PIT channel 2 programmed"
        }
        _ => "Unknown command. Type 'help'.",
    };
    let _ = writeln!(out, "{status}");
}
