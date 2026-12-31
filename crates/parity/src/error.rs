//! Why nothing was frozen or compared, or no copy of the trial was touched.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// Something did not hold. But for [`Error::Failed`], nothing was written, and no case was
/// given a word.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A file or folder could not be read or written.
    Io {
        /// What was tried, as `read` or `write`.
        doing: &'static str,
        /// The file or folder.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// Git could not be run, or answered with an error of its own.
    Git {
        /// The repository's name in the profile.
        repository: String,
        /// What it said.
        said: String,
    },
    /// A commit or an object is not in the history that is here.
    History {
        /// The repository's name in the profile.
        repository: String,
        /// The commit or the object.
        object: String,
        /// Why it may be missing.
        clone: Kept,
    },
    /// The profile is not one, or what it pins does not hold.
    Profile(String),
    /// A case's files cannot be told from its imports.
    Import {
        /// The file, as the case tree names it.
        file: String,
        /// The line of the import.
        line: usize,
        /// What is wrong with it.
        fault: String,
    },
    /// A manifest does not agree with itself, or with its sources.
    Manifest {
        /// The manifest's file.
        path: PathBuf,
        /// What does not agree.
        fault: String,
    },
    /// A run is none, or does not agree with itself.
    Results {
        /// The run's folder.
        path: PathBuf,
        /// What does not agree.
        fault: String,
    },
    /// Two manifests do not belong together.
    Pair(String),
    /// A later revision or local changes were asked for in a way that cannot be.
    Revision(String),
    /// A manifest may not be written there.
    Output {
        /// The place asked for.
        path: PathBuf,
        /// The rule it breaks.
        rule: String,
    },
    /// A target is not shown to be a copy of ours, so nothing was done to it: the fact.
    Refused(String),
    /// Something was done to a copy of ours, and did not go as it must.
    Failed(String),
}

/// What kind of clone a history was looked for in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// One with its whole history, as far as Git says.
    Whole,
    /// One cut at a depth.
    Shallow,
    /// One that leaves objects at its remote until they are asked for.
    Partial,
}

impl Error {
    /// An [`Error::Io`] of `path`.
    pub(crate) fn io(
        doing: &'static str,
        path: impl Into<PathBuf>,
    ) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io {
            doing,
            path,
            source,
        }
    }
}

impl fmt::Display for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Whole => "is neither shallow nor partial",
            Self::Shallow => "is shallow",
            Self::Partial => "is partial",
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                doing,
                path,
                source,
            } => write!(f, "cannot {doing} {}: {source}", path.display()),
            Self::Git { repository, said } => write!(f, "git, in `{repository}`: {said}"),
            Self::History {
                repository,
                object,
                clone,
            } => write!(
                f,
                "{object} is not in the history of `{repository}` that is here, a clone that \
                 {clone}; nothing was fetched: bring its full history, then try again"
            ),
            Self::Profile(fault) => write!(f, "the profile does not hold: {fault}"),
            Self::Import { file, line, fault } => write!(f, "{file}:{line}: {fault}"),
            Self::Manifest { path, fault } | Self::Results { path, fault } => {
                write!(f, "{}: {fault}", path.display())
            }
            Self::Pair(fault) => write!(f, "the two do not belong together: {fault}"),
            Self::Output { path, rule } => {
                write!(f, "nothing is written to {}: {rule}", path.display())
            }
            Self::Refused(fact) => write!(f, "refused, and nothing was changed: {fact}"),
            Self::Revision(fault) | Self::Failed(fault) => f.write_str(fault),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Git { .. }
            | Self::History { .. }
            | Self::Profile(_)
            | Self::Import { .. }
            | Self::Manifest { .. }
            | Self::Results { .. }
            | Self::Pair(_)
            | Self::Revision(_)
            | Self::Output { .. }
            | Self::Refused(_)
            | Self::Failed(_) => None,
        }
    }
}
