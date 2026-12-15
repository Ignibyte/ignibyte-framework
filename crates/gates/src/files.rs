//! The folder walk the detectors share.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::error::Error;

/// Every file under `folder`, in path order. A link is read as the file it
/// points to, and never followed into a folder.
///
/// # Errors
///
/// [`Error::Read`] when a folder cannot be listed.
pub fn files(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut files = Vec::new();
    for path in entries(folder)? {
        let metadata = fs::symlink_metadata(&path).map_err(|cause| Error::Read {
            path: path.clone(),
            source: cause,
        })?;
        if metadata.is_dir() {
            files.extend(self::files(&path)?);
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

/// The entries of `folder`, in path order.
///
/// # Errors
///
/// [`Error::Read`] when `folder` cannot be listed.
pub fn entries(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let read = |cause| Error::Read {
        path: folder.to_path_buf(),
        source: cause,
    };
    let listing = fs::read_dir(folder).map_err(read)?;
    let mut paths: Vec<PathBuf> = listing
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .map_err(read)?;
    paths.sort();
    Ok(paths)
}

/// Reads `path` as text.
///
/// # Errors
///
/// [`Error::Read`] when it cannot be read or is not UTF-8.
pub fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|cause| Error::Read {
        path: path.to_path_buf(),
        source: cause,
    })
}
