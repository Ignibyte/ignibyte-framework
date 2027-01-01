//! Why something was not done.

use std::error::Error;
use std::fmt;

use ignibyte_project::Refusal;

/// The command's own words. The rest are those of `crates/project/CONTRACT.md` and, for what an
/// engine's adapter answers, of `crates/adapter/PROTOCOL.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Word {
    /// The engine's release is known, and nothing here can work on its projects.
    AdapterMissing,
    /// The adapter has other bytes than the one that was installed.
    AdapterDiffers,
    /// There is no program here that opens a browser.
    BrowserMissing,
    /// The adapter ended without an answer, or with one that is none.
    Failed,
    /// The id was another request's.
    IdTaken,
    /// A person settled that it was not done, or nothing was ever started.
    NotDone,
    /// The release was not seen to work here as it is now, so it makes no new project.
    Unqualified,
    /// Nobody knows what came of a request in the same project.
    Unsettled,
}

impl Word {
    /// The word as it is written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AdapterMissing => "adapter-missing",
            Self::AdapterDiffers => "adapter-differs",
            Self::BrowserMissing => "browser-missing",
            Self::Failed => "failed",
            Self::IdTaken => "id-taken",
            Self::NotDone => "not-done",
            Self::Unqualified => "unqualified",
            Self::Unsettled => "unsettled",
        }
    }
}

/// One word, what is wrong with what to do, and the code to end with.
#[derive(Debug)]
pub struct Fault {
    word: String,
    says: String,
    exit: u8,
    source: Option<Refusal>,
}

/// The exit code of a refusal: nothing was written, and no program of a release was started.
const REFUSED: u8 = 2;

/// The exit code of what failed once something was begun.
const FAILED: u8 = 1;

impl Fault {
    /// A refusal by a word of the command's own.
    #[must_use]
    pub fn new(word: Word, says: impl Into<String>) -> Self {
        Self::told(word.as_str(), says, REFUSED)
    }

    /// What an adapter answered, or what is known when it answered nothing, with its `exit`.
    pub(crate) fn told(word: &str, says: impl Into<String>, exit: u8) -> Self {
        Self {
            word: word.to_owned(),
            says: says.into(),
            exit,
            source: None,
        }
    }

    /// The same, of what was begun by then: whatever refused it, something may have been written.
    #[must_use]
    pub(crate) fn begun(mut self) -> Self {
        self.exit = FAILED;
        self
    }

    /// The same, and what else to do.
    #[must_use]
    pub(crate) fn and(mut self, says: &str) -> Self {
        self.says = format!("{}; {says}", self.says);
        self
    }

    /// Its word.
    #[must_use]
    pub fn word(&self) -> &str {
        &self.word
    }

    /// What it says, without its word.
    #[must_use]
    pub fn says(&self) -> &str {
        &self.says
    }

    /// The code to end with: 2 when nothing was done, else 1.
    #[must_use]
    pub const fn exit(&self) -> u8 {
        self.exit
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
            // Whoever reads it here has this command, which has the same word.
            .replace("`ignibyte-project relock ", "`ignibyte relock ");
        Self {
            word: word.to_owned(),
            says,
            exit: REFUSED,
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

/// The refusal of a call that is wrong in itself.
pub(crate) fn usage(says: impl Into<String>) -> Fault {
    Refusal::new(ignibyte_project::Word::Usage, says).into()
}
