//! Where a manifest may be written.

use std::fs;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;

use crate::error::Error;
use crate::git;

/// Who may read a manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// Anyone: it is of public files.
    Anyone,
    /// The user alone.
    Owner,
}

/// The bits of a mode that let anyone but the owner in.
const OTHERS: u32 = 0o077;

/// The mode of a private manifest.
const PRIVATE: u32 = 0o600;

/// The mode of a public one, before the user's own mask.
const PUBLIC: u32 = 0o666;

/// Whether a manifest for `reader` may be written at `path`, for the checkout at `root`.
///
/// # Errors
///
/// [`Error::Output`] when a file is there already. For [`Reader::Owner`], also when the
/// folder, by its real path, is outside the checkout, is not ignored by it, lets anyone
/// but the checkout's owner in, or is in a repository of its own that has a remote.
pub fn may_write(path: &Path, reader: Reader, root: &Path) -> Result<(), Error> {
    let refused = |rule: &str| Error::Output {
        path: path.to_path_buf(),
        rule: rule.to_owned(),
    };
    if path.symlink_metadata().is_ok() {
        return Err(refused(
            "a file is there already, and none is ever replaced",
        ));
    }
    let folder = folder(path);
    let real = folder.canonicalize().map_err(Error::io("read", &folder))?;
    if reader == Reader::Anyone {
        return Ok(());
    }
    let root = root.canonicalize().map_err(Error::io("read", root))?;
    let Ok(inside) = real.strip_prefix(&root) else {
        return Err(refused(
            "it is private, and the folder is outside this checkout",
        ));
    };
    let name = path.file_name().unwrap_or_default();
    if !git::ignores(&root, &inside.join(name)) {
        return Err(refused(
            "it is private, and this repository does not ignore the place",
        ));
    }
    let about = |path: &Path| fs::metadata(path).map_err(Error::io("read", path));
    let (its, owner) = (about(&real)?, about(&root)?.uid());
    if its.mode() & OTHERS != 0 || its.uid() != owner {
        return Err(refused(
            "it is private, and the folder is not the owner's alone (mode 700)",
        ));
    }
    if git::top(&real).is_none_or(|top| top != root) && git::has_remote(&real) {
        return Err(refused(
            "it is private, and the folder's own repository has a remote",
        ));
    }
    Ok(())
}

/// Writes `text` to `path`, whole or not at all.
///
/// # Errors
///
/// [`Error::Output`] as [`may_write`] says, and [`Error::Io`] when it cannot be written.
pub fn write(path: &Path, text: &str, reader: Reader, root: &Path) -> Result<(), Error> {
    may_write(path, reader, root)?;
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}", std::process::id()));
    let beside = PathBuf::from(beside);
    let mode = match reader {
        Reader::Anyone => PUBLIC,
        Reader::Owner => PRIVATE,
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&beside)
        .map_err(Error::io("write", &beside))?;
    // A link is made only where nothing is, so a file that came since is kept.
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::hard_link(&beside, path));
    fs::remove_file(&beside).map_err(Error::io("remove", &beside))?;
    written.map_err(|source| {
        if source.kind() == ErrorKind::AlreadyExists {
            Error::Output {
                path: path.to_path_buf(),
                rule: "a file is there already, and none is ever replaced".to_owned(),
            }
        } else {
            Error::io("write", path)(source)
        }
    })
}

/// The folder `path` is in.
fn folder(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}
