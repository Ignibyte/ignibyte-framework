//! Files read without following a link, waiting on a pipe or taking in more than is due.

use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;

use sha2::Digest;
use sha2::Sha256;

use crate::refusal::Refusal;
use crate::refusal::Word;

/// What the system is told so that opening a link is an error (`O_NOFOLLOW`).
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const NO_LINK: i32 = 0o400_000;
/// The same, on Linux for arm64.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const NO_LINK: i32 = 0o100_000;
/// The same, on macOS.
#[cfg(target_os = "macos")]
const NO_LINK: i32 = 0x100;

/// What the system is told so that opening a pipe does not wait (`O_NONBLOCK`).
#[cfg(target_os = "linux")]
const NO_WAIT: i32 = 0o4_000;
/// The same, on macOS.
#[cfg(target_os = "macos")]
const NO_WAIT: i32 = 0x4;

/// The longest path a document may name.
const LONGEST: usize = 512;

/// How much of a file is hashed at a time.
const PIECE: usize = 64 * 1024;

/// The SHA-256 of `bytes`, in lower-case hex digits.
#[must_use]
pub fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// `bytes` in lower-case hex digits.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether `text` is `digits` lower-case hex digits.
#[must_use]
pub fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `text` is a path below a folder, written the one way there is.
pub(crate) fn is_below(text: &str) -> bool {
    text.len() <= LONGEST
        && !text.chars().any(|c| c.is_control() || c == '\\')
        && text
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Where `below` is in `root`, when it is there and no part of it is a link.
///
/// # Errors
///
/// `unsafe-path` for a link or a path that leaves `root`, and `unreadable`.
pub(crate) fn place(root: &Path, below: &str) -> Result<Option<PathBuf>, Refusal> {
    if !is_below(below) {
        return Err(Refusal::new(
            Word::UnsafePath,
            format!("`{}` is no path inside a project", below.escape_debug()),
        ));
    }
    let mut path = root.to_owned();
    for part in below.split('/') {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(its) if its.is_symlink() => return Err(link(&path)),
            Ok(_) => {}
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(Refusal::io("look at", &path)(error)),
        }
    }
    Ok(Some(path))
}

/// The refusal of a link.
fn link(path: &Path) -> Refusal {
    Refusal::new(
        Word::UnsafePath,
        format!(
            "{} is a link, and links are not followed; put the file itself there",
            path.display()
        ),
    )
}

/// Opens the normal file `path`, of `most` bytes at the most. `None` when it is not there.
fn open(path: &Path, most: u64) -> Result<Option<File>, Refusal> {
    match fs::symlink_metadata(path) {
        Ok(its) if its.is_symlink() => return Err(link(path)),
        Ok(_) => {}
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Ok(None);
        }
        Err(error) => return Err(Refusal::io("look at", path)(error)),
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(NO_LINK | NO_WAIT)
        .open(path)
        .map_err(Refusal::io("open", path))?;
    let its = file.metadata().map_err(Refusal::io("look at", path))?;
    if !its.is_file() {
        return Err(Refusal::new(
            Word::UnsafePath,
            format!("{} is not a normal file", path.display()),
        ));
    }
    if its.len() > most {
        return Err(large(path, most));
    }
    Ok(Some(file))
}

/// The refusal of a file over `most` bytes.
fn large(path: &Path, most: u64) -> Refusal {
    Refusal::new(
        Word::UnsafePath,
        format!("{} has more than {most} bytes", path.display()),
    )
}

/// What the normal file `path` holds, `most` bytes at the most. `None` when it is not there.
///
/// # Errors
///
/// `unsafe-path` for a link, for what is no normal file and for one too large, and
/// `unreadable`.
pub fn bytes(path: &Path, most: u64) -> Result<Option<Vec<u8>>, Refusal> {
    let Some(file) = open(path, most)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    let read = file
        .take(most.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(Refusal::io("read", path))?;
    // It may have grown since it was looked at.
    if u64::try_from(read).is_ok_and(|read| read <= most) {
        Ok(Some(bytes))
    } else {
        Err(large(path, most))
    }
}

/// What the normal file `below` holds in `root`, `most` bytes at the most. `None` when it is not
/// there. Nothing is opened through a link, whichever part of `below` it is.
///
/// # Errors
///
/// `unsafe-path` for a path that leaves `root`, for a link in it and for what [`bytes`] refuses,
/// and `unreadable`.
pub fn within(root: &Path, below: &str, most: u64) -> Result<Option<Vec<u8>>, Refusal> {
    match place(root, below)? {
        Some(path) => bytes(&path, most),
        None => Ok(None),
    }
}

/// The SHA-256 of the normal file `path`, of any size. `None` when it is not there.
///
/// # Errors
///
/// `unsafe-path` for a link and for what is no normal file, and `unreadable`.
pub fn sha256_of(path: &Path) -> Result<Option<String>, Refusal> {
    let Some(mut file) = open(path, u64::MAX)? else {
        return Ok(None);
    };
    let mut hash = Sha256::new();
    let mut piece = vec![0; PIECE];
    loop {
        let read = file.read(&mut piece).map_err(Refusal::io("read", path))?;
        if read == 0 {
            return Ok(Some(hex(&hash.finalize())));
        }
        hash.update(piece.get(..read).unwrap_or_default());
    }
}
