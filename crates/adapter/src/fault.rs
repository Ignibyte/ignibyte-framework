//! Why a request was not done.

use std::error::Error;
use std::fmt;

use ignibyte_project::Refusal;

/// The adapter's own words. The rest are those of `crates/project/CONTRACT.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Word {
    /// The operation is none of the six.
    UnknownOperation,
    /// There is no cargo, or not the toolchain the project names.
    CompilerMissing,
    /// There is no node or no npm.
    NodeMissing,
    /// A generated file is not what its spec writes.
    GeneratedDiffers,
    /// A program ran and did not end well.
    Failed,
    /// An app was made, and its record was refused.
    UnrecordedAfter,
}

impl Word {
    /// The word as it is written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnknownOperation => "unknown-operation",
            Self::CompilerMissing => "compiler-missing",
            Self::NodeMissing => "node-missing",
            Self::GeneratedDiffers => "generated-differs",
            Self::Failed => "failed",
            Self::UnrecordedAfter => "unrecorded-after",
        }
    }
}

/// One word, and what is wrong with what to do. What was done until then is in the answer.
#[derive(Debug)]
pub struct Fault {
    word: &'static str,
    says: String,
    source: Option<Refusal>,
}

impl Fault {
    /// A fault by a word of the adapter's.
    #[must_use]
    pub fn new(word: Word, says: impl Into<String>) -> Self {
        Self {
            word: word.as_str(),
            says: says.into(),
            source: None,
        }
    }

    /// Its word.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        self.word
    }

    /// What it says, without its word.
    #[must_use]
    pub fn says(&self) -> &str {
        &self.says
    }
}

impl From<Refusal> for Fault {
    fn from(refusal: Refusal) -> Self {
        let word = refusal.word().as_str();
        let says = refusal.to_string();
        let says = says
            .strip_prefix(word)
            .and_then(|says| says.strip_prefix(": "))
            .unwrap_or(&says)
            .to_owned();
        Self {
            word,
            says,
            source: Some(refusal),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.word, self.says)
    }
}

impl Error for Fault {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| -> &(dyn Error + 'static) { source })
    }
}
