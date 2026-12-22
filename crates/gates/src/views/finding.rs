//! What the views detector reports: a [`Finding`] and its [`Rule`].

use std::fmt;
use std::path::PathBuf;

/// The rule a finding breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// The template does not compile.
    Broken,
    /// The template is named, and is not there.
    Absent,
    /// The template reads a name nothing gives it.
    Ungiven,
    /// A page gives a name every page is given already.
    Taken,
    /// A view is drawn with values nothing holds to its template.
    Loose,
    /// A component does not say what it may be given, or says it wrongly.
    Undeclared,
    /// A component or a layout is given what it does not take, or not what it
    /// needs.
    Prop,
    /// The library's form view does not send a form's keys through `form_keys`.
    Keyless,
    /// The library's form view does not say which fields of a stale form changed.
    Unsaid,
    /// A form posts, or a cancel link goes, to an address no route answers.
    Nowhere,
}

impl Rule {
    /// The rule's name, as a finding prints it and a planted case marks it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Broken => "broken",
            Self::Absent => "absent",
            Self::Ungiven => "ungiven",
            Self::Taken => "taken",
            Self::Loose => "loose",
            Self::Undeclared => "undeclared",
            Self::Prop => "prop",
            Self::Keyless => "keyless",
            Self::Unsaid => "unsaid",
            Self::Nowhere => "nowhere",
        }
    }
}

/// One rule broken, at a line of a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    /// The file, relative to the root the detector was given.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: usize,
    /// The rule.
    pub rule: Rule,
    /// What was found, and the way instead.
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (path, line, rule) = (self.path.display(), self.line, self.rule.name());
        write!(f, "{path}:{line}: {rule}: {}", self.message)
    }
}
