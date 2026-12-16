//! What the scaffold detector reports: a [`Finding`] and its [`Rule`].

use std::fmt;
use std::path::PathBuf;

/// The scaffold rule a finding breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// No recipe writes the file, and none declares it a seam.
    Unwritten,
    /// The file holds an `@generated` header line, and no recipe writes it
    /// as a generated or `once` file.
    Marked,
    /// The file is a layout, and lacks a region its list requires.
    Regionless,
}

impl Rule {
    /// The rule's name, as a finding prints it and the pin's table names
    /// it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Unwritten => "unwritten",
            Self::Marked => "marked",
            Self::Regionless => "regionless",
        }
    }
}

/// One file that breaks a scaffold rule.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    /// Relative to the root the detector was given.
    pub path: PathBuf,
    /// The rule.
    pub rule: Rule,
    /// The region a layout lacks; none for the other rules.
    pub region: Option<String>,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, path) = (self.rule.name(), self.path.display());
        match &self.rule {
            Rule::Unwritten => write!(
                f,
                "{name} {path}: no recipe writes it, and none declares it a seam; make it with \
                 its `ignibyte make:*` command, or remove it"
            ),
            Rule::Marked => write!(
                f,
                "{name} {path}: it holds an `@generated` line, and no recipe generates it; \
                 remove the line, or the file"
            ),
            Rule::Regionless => write!(
                f,
                "{name} {path}: it lacks `data-region={{region('{region}')}}`, which its list of \
                 regions requires exactly once; every page stands in it",
                region = self.region.as_deref().unwrap_or_default()
            ),
        }
    }
}
