//! What the markup detector reports: a [`Finding`] and its [`Rule`].

use std::fmt;
use std::path::Path;
use std::path::PathBuf;

/// The markup rule a finding breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// A string literal in the app's Rust holds an HTML tag.
    Tag,
    /// A TSX or JSX file.
    Tsx,
    /// An HTML file outside `resources/views/`.
    Template,
    /// A value printed as markup.
    Safe,
    /// A value printed in a tag with no quotes around it, or that would end
    /// them.
    Bare,
    /// A value printed into what the browser runs.
    Expression,
}

impl Rule {
    /// The rule's name, as a finding prints it and a planted case marks it,
    /// and the way instead.
    #[must_use]
    pub fn parts(self) -> (&'static str, &'static str) {
        match self {
            Self::Tag => (
                "tag",
                "Rust holds no markup; pass values to a template built from the library",
            ),
            Self::Tsx => (
                "tsx",
                "a page is a template from a recipe, under resources/views/",
            ),
            Self::Template => (
                "template",
                "a page is a template from a recipe, under resources/views/",
            ),
            Self::Safe => (
                "safe",
                "print the value as text, and write the markup in a template",
            ),
            Self::Bare => (
                "bare",
                "print it in an attribute's value, in double quotes, or JSON in single ones",
            ),
            Self::Expression => (
                "expression",
                "give it as data, data-signals='{{ value|tojson }}', and name the signal",
            ),
        }
    }
}

/// One markup rule broken, at a line of a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Finding {
    /// The file, under the root the detector was given.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: usize,
    /// The rule.
    pub rule: Rule,
    /// What was found.
    pub message: String,
}

impl Finding {
    /// A finding of `rule` at `line` of `path`.
    #[must_use]
    pub fn new(path: &Path, line: usize, rule: Rule, message: &str) -> Self {
        Self {
            path: path.to_path_buf(),
            line,
            rule,
            message: message.to_owned(),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (rule, instead) = self.rule.parts();
        let (path, line, message) = (self.path.display(), self.line, &self.message);
        write!(f, "{path}:{line}: {rule}: {message}; {instead}")
    }
}
