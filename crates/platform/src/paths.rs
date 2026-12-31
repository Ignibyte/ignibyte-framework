//! Paths as they are given, and as a shell takes them.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::ffi::OsStringExt;
use std::path;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Refusal;
use ignibyte_project::Word;

use crate::fault::Fault;
use crate::fault::usage;

/// `path` as a whole one with no link in any part of it that is there. A link on the way would
/// put an installation somewhere else than its name says.
///
/// # Errors
///
/// `unsafe-path` for a link and for `..`, and `unreadable`.
pub(crate) fn straight(path: &Path) -> Result<PathBuf, Refusal> {
    let whole = path::absolute(path).map_err(Refusal::io("find", path))?;
    // Of the whole path: what is not there yet is made later, and would lead up then.
    if whole.components().any(|part| part == Component::ParentDir) {
        return Err(Refusal::new(
            Word::UnsafePath,
            format!("{} goes up by `..`; give the path itself", path.display()),
        ));
    }
    let mut so_far = PathBuf::new();
    for part in whole.components() {
        so_far.push(part);
        match fs::symlink_metadata(&so_far) {
            Ok(its) if its.is_symlink() => {
                return Err(Refusal::new(
                    Word::UnsafePath,
                    format!(
                        "{} is a link, and links are not followed; give the path it leads to",
                        so_far.display()
                    ),
                ));
            }
            Ok(_) => {}
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                break;
            }
            Err(error) => return Err(Refusal::io("look at", &so_far)(error)),
        }
    }
    Ok(whole)
}

/// `path` as text, which a request and the choices are written in.
///
/// # Errors
///
/// `usage` when it is not UTF-8.
pub(crate) fn text(path: &Path) -> Result<&str, Fault> {
    path.to_str().ok_or_else(|| {
        usage(format!(
            "{} is not UTF-8, which a request is written in",
            path.display()
        ))
    })
}

/// `path` as one word of a POSIX shell, whatever is in it.
pub(crate) fn quoted(path: &Path) -> OsString {
    let mut word = vec![b'\''];
    for byte in path.as_os_str().as_bytes() {
        if *byte == b'\'' {
            word.extend_from_slice(br"'\''");
        } else {
            word.push(*byte);
        }
    }
    word.push(b'\'');
    OsString::from_vec(word)
}
