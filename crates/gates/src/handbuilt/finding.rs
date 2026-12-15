//! What the hand-built detector reports: a [`Finding`] and its [`Rule`].

use std::fmt;
use std::path::PathBuf;

/// The rule a finding breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// The mark is in a file that is neither a recipe's for it nor the
    /// starter's.
    Elsewhere,
    /// The mark is one more than Laravel's starter has in this file.
    Extra,
}

impl Rule {
    /// The rule's name, as a finding prints it and a planted case marks it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Elsewhere => "elsewhere",
            Self::Extra => "extra",
        }
    }
}

/// One mark that breaks a rule.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    /// Relative to the root the detector was given.
    pub path: PathBuf,
    /// The mark's line, from 1.
    pub line: usize,
    /// The rule.
    pub rule: Rule,
    /// The capability: `model`, `handler`, `middleware`, ….
    pub mark: String,
    /// The `ignibyte` commands that make one of the app's own; none when
    /// no recipe does yet.
    pub commands: Vec<String>,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, path, line, mark) =
            (self.rule.name(), self.path.display(), self.line, &self.mark);
        let what = match self.rule {
            Rule::Elsewhere => format!("a `{mark}` in a file no recipe wrote for one"),
            Rule::Extra => format!("a `{mark}` more than Laravel's starter has in this file"),
        };
        if self.commands.is_empty() {
            write!(
                f,
                "{name} {path}:{line}: {what}; no recipe makes one of the app's own yet"
            )
        } else {
            let commands: Vec<String> = self
                .commands
                .iter()
                .map(|command| format!("`{command}`"))
                .collect();
            write!(
                f,
                "{name} {path}:{line}: {what}; {} makes one",
                commands.join(" or ")
            )
        }
    }
}
