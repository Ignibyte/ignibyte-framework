//! Private folders and files, and the record of a copy.

use std::fs;
use std::fs::DirBuilder;
use std::fs::File;
use std::fs::OpenOptions;
use std::io;
use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;

use crate::error::Error;
use crate::trial::owned::Record;

/// The mode of a folder that is its owner's alone.
const FOLDER: u32 = 0o700;

/// The mode of a file that is its owner's alone.
const FILE: u32 = 0o600;

/// The bits of a mode that say who may do what.
const BITS: u32 = 0o7777;

/// What Linux is told so that opening a link is an error (`O_NOFOLLOW` on x86-64, which the
/// instance's image is for too).
const NO_LINK: i32 = 0o400_000;

/// What Linux is told so that opening a pipe does not wait for its other end (`O_NONBLOCK`).
/// It changes nothing for a normal file.
const NO_WAIT: i32 = 0o4_000;

/// The bit of a mode that lets anyone write.
const ANYONE: u32 = 0o002;

/// The name of a copy's record.
const RECORD: &str = "record.json";

/// Makes the new folder `path`, its owner's alone.
pub(super) fn folder(path: &Path) -> Result<(), Error> {
    DirBuilder::new()
        .mode(FOLDER)
        .create(path)
        .map_err(Error::io("make", path))
}

/// Writes `bytes` to `path`, its owner's alone, whole or not at all, and to the disk.
pub(super) fn file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".new");
    let beside = PathBuf::from(beside);
    // One is left there only by a kill in the middle of this.
    match fs::remove_file(&beside) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            return Err(Error::io("remove", &beside)(error));
        }
        _ => {}
    }
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE)
        .open(&beside)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&beside, path));
    written.map_err(Error::io("write", path))?;
    let Some(folder) = path.parent() else {
        return Ok(());
    };
    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(Error::io("sync", folder))
}

/// The private file `path` of `owner`, to add lines to. It is made when it is not there.
pub(super) fn log(path: &Path, owner: u32) -> Result<File, Error> {
    around(path, owner)?;
    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(FILE)
        .custom_flags(NO_LINK | NO_WAIT)
        .open(path);
    private(path, file, owner)
}

/// The private file `path` of `owner`, to be read or locked.
pub(super) fn open(path: &Path, owner: u32) -> Result<File, Error> {
    around(path, owner)?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(NO_LINK | NO_WAIT)
        .open(path);
    private(path, file, owner)
}

/// The files of `owner` in `folder` whose names end in `ending` and which a process holds. A
/// log is locked before the process that writes it is started, and is held as long as that
/// or a child it gave the log to runs.
pub(super) fn held_logs(folder: &Path, ending: &str, owner: u32) -> Result<Vec<String>, Error> {
    held(folder, owner)?;
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(Error::io("read", folder))? {
        let name = entry.map_err(Error::io("read", folder))?.file_name();
        let name = name.display().to_string();
        if name.ends_with(ending) && open(&folder.join(&name), owner)?.try_lock().is_err() {
            found.push(name);
        }
    }
    Ok(found)
}

/// Holds the folder of the file `path` to be ours, with no link anywhere on the way to it.
fn around(path: &Path, owner: u32) -> Result<(), Error> {
    path.parent().map_or(Ok(()), |folder| held(folder, owner))
}

/// The text of the private file `path` of `owner`.
pub(super) fn text(path: &Path, owner: u32) -> Result<String, Error> {
    let mut text = String::new();
    open(path, owner)?
        .read_to_string(&mut text)
        .map_err(|_| refused(path, "it cannot be read"))?;
    Ok(text)
}

/// Holds an opened `file` to what each private one is: a normal file with one name, its
/// owner's alone. It is asked of the file itself, whatever its path leads to by now.
fn private(path: &Path, file: io::Result<File>, owner: u32) -> Result<File, Error> {
    let file = file.map_err(|error| {
        let is_gone = error.kind() == ErrorKind::NotFound;
        let what = if is_gone {
            "it is not there"
        } else {
            "it is a link, or cannot be opened"
        };
        refused(path, what)
    })?;
    let its = file
        .metadata()
        .map_err(|_| refused(path, "it cannot be read"))?;
    let is_one = its.is_file() && its.nlink() == 1;
    if is_one && its.mode() & BITS == FILE && its.uid() == owner {
        Ok(file)
    } else {
        Err(refused(path, "it is no private file of this user"))
    }
}

/// The refusal of the file `path`, by its name alone.
fn refused(path: &Path, what: &str) -> Error {
    let name = path.file_name().unwrap_or_default().display();
    Error::Refused(format!("file {name}: {what}"))
}

/// Holds each folder of `names`, one in the other under `root`, to be a real folder of
/// `owner` that not anyone may write. A folder of ours is in the last.
pub(super) fn above(root: &Path, names: &[&str], owner: u32) -> Result<PathBuf, Error> {
    let mut at = root.to_path_buf();
    for name in names {
        at.push(name);
        let its = at.symlink_metadata().ok();
        let is_right =
            its.is_some_and(|its| its.is_dir() && its.uid() == owner && its.mode() & ANYONE == 0);
        if !is_right {
            return Err(Error::Refused(format!(
                "folder: {name} is no folder of this user"
            )));
        }
    }
    Ok(at)
}

/// Holds the folder `path` to what each of ours is: at its own place with no link on the
/// way, a folder, and this user's alone, `owner` being the user of the checkout.
pub(super) fn held(path: &Path, owner: u32) -> Result<(), Error> {
    let refused = |fact: &str| Error::Refused(format!("folder: {fact}"));
    let real = path
        .canonicalize()
        .map_err(|_| refused("it is not there"))?;
    if real != path {
        return Err(refused("a link is on the way"));
    }
    let its = path
        .symlink_metadata()
        .map_err(|_| refused("it cannot be read"))?;
    if its.is_dir() && its.mode() & BITS == FOLDER && its.uid() == owner {
        Ok(())
    } else {
        Err(refused("it is not this user's alone"))
    }
}

/// The record in the copy's `folder`, which is held to be ours first.
pub(super) fn read(folder: &Path, owner: u32) -> Result<Record, Error> {
    held(folder, owner)?;
    let text = text(&folder.join(RECORD), owner)
        .map_err(|error| Error::Refused(format!("record: {error}")))?;
    serde_json::from_str(&text)
        .map_err(|error| Error::Refused(format!("record: it is none, line {}", error.line())))
}

/// Writes `record` in the copy's `folder`.
pub(super) fn write(folder: &Path, record: &Record) -> Result<(), Error> {
    let text = serde_json::to_string_pretty(record)
        .map_err(|error| Error::Failed(format!("the record cannot be written: {error}")))?;
    file(&folder.join(RECORD), text.as_bytes())
}
