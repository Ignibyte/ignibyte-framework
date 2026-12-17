//! What the detectors share: the folder walk, and where an app and its
//! modules keep their Rust.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use proc_macro2::LexError;
use proc_macro2::TokenStream;

use crate::error::Error;

/// The folder of an app's, and of a module's, Rust.
const SOURCE: &str = "src";

/// The folder of an app's, and of a module's, templates.
pub const VIEWS: &str = "resources/views";

/// The folder of the app's modules.
const MODULES: &str = "modules";

/// Every folder in the app's `modules/`, by name, in order, whoever wrote
/// it.
///
/// # Errors
///
/// [`Error::Read`] when the folder cannot be listed.
pub fn modules(root: &Path) -> Result<Vec<String>, Error> {
    let folder = root.join(MODULES);
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    Ok(entries(&folder)?
        .iter()
        .filter(|path| path.is_dir())
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect())
}

/// The module the file at `relative`, a path in the app, is in; none for
/// the app's own.
#[must_use]
pub fn module(relative: &Path) -> Option<&str> {
    relative.strip_prefix(MODULES).ok()?.iter().next()?.to_str()
}

/// Whether the file at `relative`, a path in the app, is under the app's
/// `src/` or a module's.
#[must_use]
pub fn is_source(relative: &Path) -> bool {
    let mut parts = relative.iter();
    let first = parts.next();
    first.is_some_and(|part| part == SOURCE)
        || (first.is_some_and(|part| part == MODULES)
            && parts.nth(1).is_some_and(|part| part == SOURCE))
}

/// Whether the file at `relative`, a path in the app, is under the app's
/// `resources/views/` or a module's.
#[must_use]
pub fn is_view(relative: &Path) -> bool {
    let inside = relative.strip_prefix(MODULES).map_or(relative, |path| {
        let mut parts = path.components();
        parts.next();
        parts.as_path()
    });
    inside.starts_with(VIEWS)
}

/// Every `.rs` file under the app's `src/` and each module's, in path
/// order.
///
/// # Errors
///
/// [`Error::Read`] when a folder cannot be listed.
pub fn sources(root: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut folders: Vec<PathBuf> = modules(root)?
        .iter()
        .map(|module| root.join(MODULES).join(module).join(SOURCE))
        .collect();
    folders.push(root.join(SOURCE));
    let mut out = Vec::new();
    for folder in folders.iter().filter(|folder| folder.is_dir()) {
        out.extend(files(folder)?);
    }
    out.retain(|path| path.extension().is_some_and(|extension| extension == "rs"));
    Ok(out)
}

/// The tokens of the `.rs` file at `path`.
///
/// # Errors
///
/// [`Error::Read`] when it cannot be read, and [`Error::Parse`] when it
/// does not lex.
pub fn tokens(path: &Path) -> Result<TokenStream, Error> {
    read(path)?.parse().map_err(|cause: LexError| Error::Parse {
        path: path.to_path_buf(),
        source: syn::Error::new(cause.span(), cause),
    })
}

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
