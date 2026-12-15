//! The phases of a run, in the one order they pass.

use std::fmt;

use serde::Deserialize;
use serde::Serialize;

/// A phase of a run. Their order is the run's.
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The change is told: the product model and the spec.
    Plan,
    /// The change is made, with its proofs.
    Code,
    /// What the spec promises is seen to hold.
    Test,
    /// What a reader needs is written down.
    Document,
    /// The whole is checked once more, and the spec is done.
    Complete,
}

impl Phase {
    /// The phase after this one; none after the last.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Plan => Some(Self::Code),
            Self::Code => Some(Self::Test),
            Self::Test => Some(Self::Document),
            Self::Document => Some(Self::Complete),
            Self::Complete => None,
        }
    }

    /// Its name, as a record and the command line have it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Code => "code",
            Self::Test => "test",
            Self::Document => "document",
            Self::Complete => "complete",
        }
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
