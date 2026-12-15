//! What the data detector reports: a [`Finding`] and its [`Rule`].

use std::fmt;
use std::path::PathBuf;

/// The rule a finding breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// The code names another module's models.
    Foreign,
    /// The code reaches a table by its text.
    Raw,
}

impl Rule {
    /// The rule's name, as a finding prints it and a planted case marks it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Foreign => "foreign",
            Self::Raw => "raw",
        }
    }
}

/// One line that crosses a data boundary.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    /// Relative to the root the detector was given.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: usize,
    /// The rule.
    pub rule: Rule,
    /// What the line names: `billing::models`, `db::query!`.
    pub named: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, path, line, named) = (
            self.rule.name(),
            self.path.display(),
            self.line,
            &self.named,
        );
        let why = match self.rule {
            Rule::Foreign => {
                "a module's tables are its own; ask it through a function it makes public"
            }
            Rule::Raw => "a table is reached through its model",
        };
        write!(f, "{name} {path}:{line}: `{named}`: {why}")
    }
}
