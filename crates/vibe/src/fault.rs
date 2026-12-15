//! What the rebuild says of a line of a draft.

use std::fmt;

/// A line of a draft and what is said of it: why it cannot be rebuilt, or
/// what of it the page does not keep.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fault {
    /// The line, the first being 1.
    pub line: usize,
    /// What is said of it.
    pub says: String,
}

impl Fault {
    /// `says`, of `line`.
    pub(crate) fn new(line: usize, says: impl Into<String>) -> Self {
        Self {
            line,
            says: says.into(),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.line, self.says)
    }
}
