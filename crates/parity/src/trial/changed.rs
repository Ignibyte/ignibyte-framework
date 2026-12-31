//! The files a fixture lays over its commit: a candidate that no commit holds yet.
//!
//! Each is named with its mode, its digest and its Git object, all worked out from its bytes.
//! They are taken from the checkout while it has them, and else out of Git, which has them
//! under that object once they are committed. So the list names no commit to come, and gives
//! the same files after the checkout has moved on.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Component;
use std::path::Path;

use serde::Deserialize;

use crate::digest;
use crate::error::Error;
use crate::git::Listed;
use crate::git::Repository;

/// The mode Git gives a file that cannot be run. No other is laid: what is set out for a
/// build is its owner's to read and write, and would not be the file that was named.
const FILE: &str = "100644";

/// The bit of a mode that lets a file be run by its owner.
const RUN: u32 = 0o100;

/// A file that is not the commit's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changed {
    /// Its path in the repository.
    pub path: String,
    /// Its mode, as Git keeps it, which is a plain file's.
    pub mode: String,
    /// The SHA-256 of its bytes.
    pub sha256: String,
    /// The Git object of its bytes.
    pub blob: String,
}

impl Changed {
    /// Its bytes in the checkout at `root`, or none when the checkout has another file there.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when its path is no plain one under `root`, or passes a link.
    pub fn here(&self, root: &Path) -> Result<Option<Vec<u8>>, Error> {
        let refused = |why: &str| Err(Error::Refused(format!("changed: {} {why}", self.path)));
        let is_plain = |part: Component<'_>| matches!(part, Component::Normal(_));
        let path = Path::new(&self.path);
        // Compared as text too: `a//b` and `a/./b` read as plain parts, and are other names.
        let parts: Vec<&str> = path.iter().filter_map(|part| part.to_str()).collect();
        if parts.is_empty() || !path.components().all(is_plain) || parts.join("/") != self.path {
            return refused("is no plain path of the repository");
        }
        let mut place = root.to_path_buf();
        let mut mode = None;
        for part in parts {
            place.push(part);
            let Ok(about) = fs::symlink_metadata(&place) else {
                return Ok(None);
            };
            if about.is_symlink() {
                return refused("is a link, or is behind one");
            }
            mode = about.is_file().then(|| about.permissions().mode());
        }
        let Some(mode) = mode else {
            return Ok(None);
        };
        let bytes = fs::read(&place).map_err(Error::io("read", &place))?;
        let is_it = mode & RUN == 0 && digest::of(&bytes) == self.sha256;
        Ok(is_it.then_some(bytes))
    }

    /// Why it cannot be laid over a commit whose files are `listed`, by what it says alone.
    fn fault(&self, listed: &[Listed]) -> Option<&'static str> {
        if self.mode != FILE {
            return Some("has a mode that is not laid");
        }
        if !is_hex(&self.sha256, 64) || !is_hex(&self.blob, 40) {
            return Some("has no whole digest and object");
        }
        for own in listed {
            if own.path == self.path && own.mode != self.mode {
                return Some("has another mode in the commit");
            }
            if own.path == self.path && own.object == self.blob {
                return Some("is the commit's own, and no change");
            }
            if is_under(&self.path, &own.path) || is_under(&own.path, &self.path) {
                return Some("is under a file or a link of the commit, or is a folder there");
            }
        }
        None
    }
}

/// Whether `path` is somewhere under `other`.
fn is_under(path: &str, other: &str) -> bool {
    path.strip_prefix(other)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether `text` is `length` hex digits, as Git and this tool write them.
fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f'))
}

/// The bytes of each of `changed`, by path, over a commit whose files are `listed`: from the
/// checkout at `root`, or else from `repository`. All that they say is judged before the first
/// is read.
///
/// # Errors
///
/// [`Error::Refused`] when one is named twice or under another, is the commit's own, has a
/// path, a mode or an object that no file laid there can have, or is nowhere with the bytes it
/// is named with.
pub(crate) fn read(
    changed: &[Changed],
    root: &Path,
    repository: &Repository<'_>,
    listed: &[Listed],
) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let refused =
        |one: &Changed, why: &str| Err(Error::Refused(format!("changed: {} {why}", one.path)));
    let mut seen = BTreeSet::new();
    for one in changed {
        // Told apart in no case either: on some disks they are one file.
        if !seen.insert(one.path.to_lowercase()) {
            return refused(one, "is named twice");
        }
        if changed.iter().any(|other| is_under(&one.path, &other.path)) {
            return refused(one, "is under another that is laid");
        }
        if let Some(fault) = one.fault(listed) {
            return refused(one, fault);
        }
    }
    let mut found = BTreeMap::new();
    for one in changed {
        let bytes = match one.here(root)? {
            Some(bytes) => bytes,
            None => match repository.blobs(&[&one.blob]) {
                Ok(mut bytes) => bytes.pop().unwrap_or_default(),
                Err(_) => return refused(one, "is another here, and Git has no such object"),
            },
        };
        if digest::of(&bytes) != one.sha256 || repository.object(&bytes)? != one.blob {
            return refused(one, "has other bytes than it is named with");
        }
        found.insert(one.path.clone(), bytes);
    }
    Ok(found)
}
