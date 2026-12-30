//! Puts one whole file in place, or none. Writers that keep to it exclude each other by a
//! lock on the metadata folder itself, as each engine's writers there may.

use std::ffi::OsStr;
use std::fs;
use std::fs::DirBuilder;
use std::fs::File;
use std::fs::OpenOptions;
use std::fs::TryLockError;
use std::io::ErrorKind;
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;

use rustix::fs::CWD;
use rustix::fs::RenameFlags;
use rustix::fs::renameat_with;
use rustix::io::Errno;

use crate::document;
use crate::project::FILE;
use crate::project::FOLDER;
use crate::project::MOST;
use crate::project::PATH;
use crate::provider;
use crate::provider::DIGEST;
use crate::refusal::Refusal;
use crate::refusal::Word;
use crate::safe;

/// A file is written under this, the SHA-256 of its bytes and [`AFTER`], before it has its own
/// name. So what a killed writer left is known for its own by its bytes.
const BEFORE: &str = ".pending-project.";

/// The end of such a name.
const AFTER: &str = ".json";

/// The mode of the metadata folder, which an engine may keep private records in.
const PRIVATE: u32 = 0o700;

/// The mode of the project's file, which its history keeps.
const SHARED: u32 = 0o644;

/// The metadata folder of a project, held for one writer until it is dropped.
struct Held {
    path: PathBuf,
    folder: File,
}

impl Held {
    /// Holds the metadata folder of `root`, which is there.
    fn of(root: &Path) -> Result<Self, Refusal> {
        // Refuses a link in its place.
        safe::place(root, FOLDER)?;
        let path = root.join(FOLDER);
        let folder = File::open(&path).map_err(Refusal::io("open", &path))?;
        match folder.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(Refusal::new(
                    Word::Busy,
                    format!(
                        "another writer holds {}; ask again when it is over",
                        path.display()
                    ),
                ));
            }
            Err(TryLockError::Error(error)) => return Err(Refusal::io("lock", &path)(error)),
        }
        let held = Self { path, folder };
        held.is_there()?;
        Ok(held)
    }

    /// Refuses when the folder that is held is no longer the one at its path.
    fn is_there(&self) -> Result<(), Refusal> {
        let ours = self
            .folder
            .metadata()
            .map_err(Refusal::io("look at", &self.path))?;
        let there = fs::symlink_metadata(&self.path).map_err(Refusal::io("look at", &self.path))?;
        if (ours.dev(), ours.ino()) == (there.dev(), there.ino()) {
            Ok(())
        } else {
            Err(Refusal::new(
                Word::Changed,
                format!(
                    "{} was put in another's place; look at the project",
                    self.path.display()
                ),
            ))
        }
    }

    /// Writes `bytes` beside their place, to the disk, once what killed writers left is
    /// removed. Nothing else is.
    fn pend(&self, bytes: &[u8]) -> Result<PathBuf, Refusal> {
        for entry in fs::read_dir(&self.path).map_err(Refusal::io("read", &self.path))? {
            let path = entry.map_err(Refusal::io("read", &self.path))?.path();
            if is_residue(&path) {
                clear(&path)?;
            }
        }
        let name = format!("{BEFORE}{}{AFTER}", safe::sha256(bytes));
        let pending = self.path.join(name);
        beside(&pending, bytes)?;
        Ok(pending)
    }

    /// Puts the new project's file, of `bytes`, in the folder, or leaves nothing of it there.
    fn fill(&self, bytes: &[u8], still: impl Fn() -> Result<(), Refusal>) -> Result<(), Refusal> {
        // Another may have been first: then what a killed writer left stays too.
        still()?;
        let pending = self.pend(bytes)?;
        let placed = still()
            .and_then(|()| self.is_there())
            .and_then(|()| place(&pending, &self.path.join(FILE)));
        if placed.is_err() {
            clear(&pending)?;
        }
        placed
    }

    /// Puts the folder's entries on the disk.
    fn sync(&self) -> Result<(), Refusal> {
        self.folder
            .sync_all()
            .map_err(Refusal::io("sync", &self.path))
    }
}

/// Whether the file `path` is what a killed writer left: a normal file, under the name a writer
/// gives, with the very bytes that name tells, or with none, as when it was made and not
/// yet written. Anything else under such a name is someone's, and is left alone.
pub(crate) fn is_residue(path: &Path) -> bool {
    let told = path
        .file_name()
        .and_then(OsStr::to_str)
        .and_then(|name| name.strip_prefix(BEFORE)?.strip_suffix(AFTER))
        .filter(|told| safe::is_hex(told, DIGEST));
    let Some(told) = told else {
        return false;
    };
    match safe::bytes(path, MOST) {
        Ok(Some(bytes)) => bytes.is_empty() || safe::sha256(&bytes) == told,
        // Its writer is over, and took it away.
        Ok(None) => true,
        Err(_) => false,
    }
}

/// Removes the file `path`, if it is there.
fn clear(path: &Path) -> Result<(), Refusal> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(Refusal::io("remove", path)(error))
        }
        _ => Ok(()),
    }
}

/// The refusal of a write over `path`.
fn occupied(path: &Path) -> Refusal {
    Refusal::new(
        Word::Exists,
        format!(
            "{} is there, and is not replaced; look at whose it is",
            path.display()
        ),
    )
}

/// Writes the new file `path`, whole and to the disk, or leaves none.
fn beside(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    let opened = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(SHARED)
        .open(path);
    let mut file = opened.map_err(|error| {
        if error.kind() == ErrorKind::AlreadyExists {
            occupied(path)
        } else {
            Refusal::io("write", path)(error)
        }
    })?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        clear(path)?;
    }
    written.map_err(Refusal::io("write", path))
}

/// Moves the file `pending` to `path` in one step, which replaces nothing. Before it there
/// is `pending` alone, and after it `path` alone. A folder is moved as a file is.
///
/// # Errors
///
/// `exists`, when anything has that name, a link that leads nowhere too, and `unreadable`.
pub fn place(pending: &Path, path: &Path) -> Result<(), Refusal> {
    renameat_with(CWD, pending, CWD, path, RenameFlags::NOREPLACE).map_err(|error| {
        if error == Errno::EXIST {
            occupied(path)
        } else {
            Refusal::io("write", path)(error.into())
        }
    })
}

/// Puts the project's file in `root`, which has none, once `still` says that what it stands on
/// holds. The metadata folder goes again when this made it and could not put the file there.
pub(crate) fn create(
    root: &Path,
    bytes: &[u8],
    still: impl Fn() -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    let folder = root.join(FOLDER);
    let is_made = match DirBuilder::new().mode(PRIVATE).create(&folder) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
        Err(error) => return Err(Refusal::io("make", &folder)(error)),
    };
    let held = Held::of(root)?;
    let placed = held.fill(bytes, still);
    if placed.is_err() && is_made {
        // It is held still. One with anything in it is someone's by now, and is not removed.
        match fs::remove_dir(&folder) {
            Err(error) if error.kind() != ErrorKind::DirectoryNotEmpty => {
                return Err(Refusal::io("remove", &folder)(error));
            }
            _ => {}
        }
    }
    placed?;
    held.sync()
}

/// Puts `bytes` in place of the project's file `was`, once `still` says that what it stands on
/// holds. A writer that does not take the folder's lock is seen up to the last look, just
/// before the file is put in place.
pub(crate) fn replace(
    root: &Path,
    was: &[u8],
    bytes: &[u8],
    still: impl Fn() -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    let held = Held::of(root)?;
    still()?;
    let pending = held.pend(bytes)?;
    let path = held.path.join(FILE);
    let placed = fs::metadata(&path)
        .and_then(|its| fs::set_permissions(&pending, its.permissions()))
        .map_err(Refusal::io("keep the mode of", &path))
        .and_then(|()| still())
        .and_then(|()| held.is_there())
        .and_then(|()| safe::within(root, PATH, MOST))
        .and_then(|now| {
            if now.as_deref() == Some(was) {
                fs::rename(&pending, &path).map_err(Refusal::io("write", &path))
            } else {
                Err(Refusal::new(
                    Word::Changed,
                    format!("`{PATH}` was edited meanwhile, and the edit is kept; read it again"),
                ))
            }
        });
    if placed.is_err() {
        clear(&pending)?;
    }
    placed?;
    held.sync()
}

/// Writes `text` to the new file `path`, whole or not at all.
///
/// # Errors
///
/// `exists`, for the file or for the one beside it that it is written as, `unsafe-path` for a
/// text no reader would take, and `unreadable`.
pub fn publish(path: &Path, text: &str) -> Result<(), Refusal> {
    document::fits(text, &path.display().to_string(), provider::MOST)?;
    if fs::symlink_metadata(path).is_ok() {
        return Err(occupied(path));
    }
    let mut pending = path.as_os_str().to_owned();
    pending.push(".pending");
    let pending = PathBuf::from(pending);
    beside(&pending, text.as_bytes())?;
    let placed = place(&pending, path);
    if placed.is_err() {
        clear(&pending)?;
    }
    placed
}
