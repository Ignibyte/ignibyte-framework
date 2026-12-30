//! Why a project was not read or not recorded.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::Path;

/// The one word of a refusal, which never changes: another program may act on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Word {
    /// Marks of two engines, a part of one's, or a project inside another.
    Ambiguous,
    /// Another writer holds the project's metadata.
    Busy,
    /// The project's file, or what it stands on, is not what was reviewed.
    Changed,
    /// The engine asked for is not the project's.
    EngineDiffers,
    /// The file to be written is there.
    Exists,
    /// The lock has other bytes, and the engine's packages are the same.
    LockDiffers,
    /// There is no lock where it belongs.
    LockMissing,
    /// A document cannot be read as what it says it is.
    Malformed,
    /// Nothing here is a project.
    NoProject,
    /// The lock has other packages of the engine's.
    PackagesDiffer,
    /// The release's document disagrees with the project, or with another of the same name.
    ProviderDiffers,
    /// The recorded release was not given.
    ProviderMissing,
    /// The tool given has other bytes than the release's.
    ToolDiffers,
    /// The tool given is not there.
    ToolMissing,
    /// The release says nothing of the tool on this target.
    ToolUnpinned,
    /// The document's schema is one this reader does not know.
    UnknownSchema,
    /// The system would not read or write something.
    Unreadable,
    /// The project has no file yet, and is one engine's by its marks.
    Unrecorded,
    /// A link, a device, a file too large, or a path that leaves the project.
    UnsafePath,
    /// The call itself is wrong.
    Usage,
}

impl Word {
    /// Every word there is.
    pub const ALL: [Self; 20] = [
        Self::Ambiguous,
        Self::Busy,
        Self::Changed,
        Self::EngineDiffers,
        Self::Exists,
        Self::LockDiffers,
        Self::LockMissing,
        Self::Malformed,
        Self::NoProject,
        Self::PackagesDiffer,
        Self::ProviderDiffers,
        Self::ProviderMissing,
        Self::ToolDiffers,
        Self::ToolMissing,
        Self::ToolUnpinned,
        Self::UnknownSchema,
        Self::Unreadable,
        Self::Unrecorded,
        Self::UnsafePath,
        Self::Usage,
    ];

    /// The word as it is written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ambiguous => "ambiguous",
            Self::Busy => "busy",
            Self::Changed => "changed",
            Self::EngineDiffers => "engine-differs",
            Self::Exists => "exists",
            Self::LockDiffers => "lock-differs",
            Self::LockMissing => "lock-missing",
            Self::Malformed => "malformed",
            Self::NoProject => "no-project",
            Self::PackagesDiffer => "packages-differ",
            Self::ProviderDiffers => "provider-differs",
            Self::ProviderMissing => "provider-missing",
            Self::ToolDiffers => "tool-differs",
            Self::ToolMissing => "tool-missing",
            Self::ToolUnpinned => "tool-unpinned",
            Self::UnknownSchema => "unknown-schema",
            Self::Unreadable => "unreadable",
            Self::Unrecorded => "unrecorded",
            Self::UnsafePath => "unsafe-path",
            Self::Usage => "usage",
        }
    }
}

/// Nothing was read as true and nothing was written.
#[derive(Debug)]
pub struct Refusal {
    word: Word,
    says: String,
    source: Option<io::Error>,
}

impl Refusal {
    /// A refusal by `word`, which `says` what is wrong and what to do.
    #[must_use]
    pub fn new(word: Word, says: impl Into<String>) -> Self {
        Self {
            word,
            says: says.into(),
            source: None,
        }
    }

    /// The system's own error, from `doing` something to `path`.
    pub(crate) fn io(doing: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        let says = format!("cannot {doing} {}", path.display());
        move |source| Self {
            word: Word::Unreadable,
            says,
            source: Some(source),
        }
    }

    /// Its word.
    #[must_use]
    pub const fn word(&self) -> Word {
        self.word
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.word.as_str(), self.says)?;
        match &self.source {
            Some(source) => write!(f, ": {source}"),
            None => Ok(()),
        }
    }
}

impl Error for Refusal {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| -> &(dyn Error + 'static) { source })
    }
}
