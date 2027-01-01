//! What is at a path, looked at with no link followed.

use std::ffi::OsString;
use std::fs;
use std::fs::DirBuilder;
use std::fs::File;
use std::io;
use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ignibyte_project::Refusal;
use ignibyte_project::Word;
use rustix::fs::Access;
use rustix::fs::AtFlags;
use rustix::fs::CWD;
use rustix::fs::Mode;
use rustix::fs::OFlags;
use rustix::fs::accessat;
use rustix::fs::linkat;
use rustix::io::Errno;

/// The mode of a document and of the marker.
pub const PLAIN: u32 = 0o600;

/// The mode of a program that is installed: nobody writes to it.
pub const PROGRAM: u32 = 0o555;

/// What is at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum There {
    /// Nothing.
    Nothing,
    /// A folder.
    Folder,
    /// Anything that is no folder and no link.
    File,
    /// A link, wherever it leads.
    Link,
}

/// What is at `path`.
///
/// # Errors
///
/// `unreadable`.
pub fn there(path: &Path) -> Result<There, Refusal> {
    match fs::symlink_metadata(path) {
        Ok(its) if its.is_symlink() => Ok(There::Link),
        Ok(its) if its.is_dir() => Ok(There::Folder),
        Ok(_) => Ok(There::File),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(There::Nothing)
        }
        Err(error) => Err(Refusal::io("look at", path)(error)),
    }
}

/// The refusal of what has a place this would need, and did not come from it.
#[must_use]
pub fn taken(path: &Path) -> Refusal {
    Refusal::new(
        Word::Exists,
        format!(
            "{} is there, and is not what this puts there; look at whose it is, for it is left",
            path.display()
        ),
    )
}

/// Whether the folder `path` is there itself. A link and a file are refused.
///
/// # Errors
///
/// `exists` for a file, `unsafe-path` for a link, and `unreadable`.
pub fn is_folder(path: &Path) -> Result<bool, Refusal> {
    match there(path)? {
        There::Nothing => Ok(false),
        There::Folder => Ok(true),
        There::File => Err(taken(path)),
        There::Link => Err(Refusal::new(
            Word::UnsafePath,
            format!(
                "{} is a link, and links are not followed; look at whose it is, for it is left",
                path.display()
            ),
        )),
    }
}

/// Makes the folder `path`, of `mode`, when it is not there.
///
/// # Errors
///
/// What [`is_folder`] refuses, and `unreadable`.
pub fn folder(path: &Path, mode: u32) -> Result<(), Refusal> {
    if is_folder(path)? {
        return Ok(());
    }
    match DirBuilder::new().mode(mode).create(path) {
        // Another writer was first.
        Err(error) if error.kind() == ErrorKind::AlreadyExists => is_folder(path).map(|_| ()),
        done => done.map_err(Refusal::io("make", path)),
    }
}

/// The names in the folder `path`, in order.
///
/// # Errors
///
/// `unreadable`.
pub fn names(path: &Path) -> Result<Vec<OsString>, Refusal> {
    let entries = fs::read_dir(path).map_err(Refusal::io("read", path))?;
    let names: io::Result<Vec<OsString>> = entries.map(|entry| Ok(entry?.file_name())).collect();
    let mut names = names.map_err(Refusal::io("read", path))?;
    names.sort();
    Ok(names)
}

/// Opens the normal file `path` to read. `None` when it is not there.
pub(crate) fn open(path: &Path) -> Result<Option<File>, Refusal> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match rustix::fs::open(path, flags, Mode::empty()) {
        Ok(file) => File::from(file),
        Err(Errno::NOENT | Errno::NOTDIR) => return Ok(None),
        Err(Errno::LOOP) => {
            return Err(Refusal::new(
                Word::UnsafePath,
                format!("{} is a link, and links are not followed", path.display()),
            ));
        }
        Err(error) => return Err(Refusal::io("open", path)(error.into())),
    };
    let its = file.metadata().map_err(Refusal::io("look at", path))?;
    if its.is_file() {
        Ok(Some(file))
    } else {
        Err(Refusal::new(
            Word::UnsafePath,
            format!("{} is not a normal file", path.display()),
        ))
    }
}

/// Whether `file` is what `path` leads to now, and no link.
pub(crate) fn is_at(file: &File, path: &Path) -> Result<bool, Refusal> {
    let ours = file.metadata().map_err(Refusal::io("look at", path))?;
    match fs::symlink_metadata(path) {
        Ok(its) => Ok((its.dev(), its.ino()) == (ours.dev(), ours.ino())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(Refusal::io("look at", path)(error)),
    }
}

/// Writes `bytes` to the new file `path`, of `mode`, to the disk. The file has no name until it
/// is whole, so a call that is killed leaves no part of one, and nothing that has the name is
/// written into.
///
/// # Errors
///
/// `exists` when anything has the name, and `unreadable`.
pub fn write(path: &Path, bytes: &[u8], mode: u32) -> Result<(), Refusal> {
    nameless(path, bytes, mode).and_then(|file| name(&file, path))
}

/// Writes the new file `path` as [`write()`] does, and gives it back locked for this opening of it
/// alone. It is locked before it has a name, so nobody ever finds it there and free.
///
/// # Errors
///
/// What [`write()`] refuses.
pub fn locked(path: &Path, bytes: &[u8], mode: u32) -> Result<File, Refusal> {
    let file = nameless(path, bytes, mode)?;
    file.lock().map_err(Refusal::io("lock", path))?;
    name(&file, path)?;
    Ok(file)
}

/// A file with `bytes` and `mode` beside where `path` will be, on the disk and with no name.
fn nameless(path: &Path, bytes: &[u8], mode: u32) -> Result<File, Refusal> {
    let above = path.parent().unwrap_or(Path::new("/"));
    let flags = OFlags::TMPFILE | OFlags::RDWR | OFlags::CLOEXEC;
    let mut file = rustix::fs::open(above, flags, Mode::RUSR | Mode::WUSR)
        .map(File::from)
        .map_err(|error| Refusal::io("write", path)(error.into()))?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.set_permissions(fs::Permissions::from_mode(mode)))
        .and_then(|()| file.sync_all());
    written.map_err(Refusal::io("write", path))?;
    Ok(file)
}

/// Gives `file` the name `path`, which nothing has.
fn name(file: &File, path: &Path) -> Result<(), Refusal> {
    let nameless = format!("/proc/self/fd/{}", file.as_raw_fd());
    match linkat(CWD, nameless, CWD, path, AtFlags::SYMLINK_FOLLOW) {
        Err(Errno::EXIST) => Err(taken(path)),
        named => named.map_err(|error| Refusal::io("write", path)(error.into())),
    }
}

/// The bytes of the normal file `path`. `None` when it is not there.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, Refusal> {
    let Some(mut file) = open(path)? else {
        return Ok(None);
    };
    let mut all = Vec::new();
    file.read_to_end(&mut all)
        .map_err(Refusal::io("read", path))?;
    Ok(Some(all))
}

/// Whether this user may start the program `path`, as the system says it.
///
/// # Errors
///
/// `unreadable`.
pub fn may_run(path: &Path) -> Result<bool, Refusal> {
    match accessat(CWD, path, Access::EXEC_OK, AtFlags::EACCESS) {
        Ok(()) => Ok(true),
        Err(Errno::ACCESS) => Ok(false),
        Err(error) => Err(Refusal::io("look at", path)(error.into())),
    }
}

/// Refuses the file `path` when it has another name somewhere, for then it may be someone's.
pub(crate) fn alone(path: &Path) -> Result<(), Refusal> {
    let its = fs::symlink_metadata(path).map_err(Refusal::io("look at", path))?;
    if its.nlink() == 1 {
        return Ok(());
    }
    Err(Refusal::new(
        Word::UnsafePath,
        format!(
            "{} has another name somewhere, which this never gives a file; nothing was deleted, \
             so look at whose it is",
            path.display()
        ),
    ))
}

/// Puts the entries of the folder `path` on the disk.
///
/// # Errors
///
/// `unreadable`.
pub fn sync(path: &Path) -> Result<(), Refusal> {
    File::open(path)
        .and_then(|folder| folder.sync_all())
        .map_err(Refusal::io("sync", path))
}
