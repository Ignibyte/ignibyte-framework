//! Why a detector could not judge a root.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// A detector could not read or parse what it was given. A gate that gets
/// one fails: a file it cannot judge is never passed over.
#[derive(Debug)]
pub enum Error {
    /// A folder or file could not be read.
    Read {
        /// The folder or file.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// A file is not Rust that `syn` reads as tokens.
    Parse {
        /// The file.
        path: PathBuf,
        /// The cause, with its place in the file.
        source: syn::Error,
    },
    /// The written set could not be found: the errors `ignibyte regenerate
    /// --check` would answer there.
    Written {
        /// The root it was given.
        root: PathBuf,
        /// The cause.
        source: ignibyte_recipes::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::Parse { path, source } => {
                let at = source.span().start();
                write!(f, "cannot parse {}:{}: {source}", path.display(), at.line)
            }
            Self::Written { root, source } => write!(
                f,
                "cannot find what the recipes write into {}: {source}",
                root.display()
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::Written { source, .. } => Some(source),
        }
    }
}
