//! Why a command stopped. `main` prints the reason after `ignibyte: ` and
//! exits 1.

use std::fmt;
use std::io;

/// Why a command stopped before it finished.
#[derive(Debug)]
pub enum Error {
    /// The command refuses what it was asked, or a program it ran failed,
    /// for the reason given. Nothing was written, unless the reason says what
    /// was.
    Refused(String),
    /// One or more specs, an entity's or a page's, are refused, one line
    /// each. Nothing was written.
    Specs(Vec<String>),
    /// One or more drafts hold what cannot be rebuilt, one line each.
    /// Nothing was written.
    Drafts(Vec<String>),
    /// One or more pages are not like the drafts they were made from, one line
    /// for each way.
    Unlike(Vec<String>),
    /// `audit` opened the app's pages, and some have faults, one line each.
    Audit(Vec<String>),
    /// `regenerate --check` found files that differ from what the recipes
    /// write, one line each.
    Drift(Vec<String>),
    /// `trace` found where the product model and the app differ, one line
    /// each.
    Trace(Vec<String>),
    /// `check` ran every check, and some are red. Each said why as it ran.
    Check {
        /// The red checks, in the order they ran.
        red: Vec<String>,
        /// How many ran.
        count: usize,
    },
    /// `wf guard` refuses what a client is about to do, for the reason given.
    Blocked(String),
    /// A file or folder could not be read or written.
    Io {
        /// What was being done, with the path.
        what: String,
        /// The cause.
        source: io::Error,
    },
    /// A recipe, or what it renders, is broken: a fault in `ignibyte` itself.
    Recipe(String),
}

impl Error {
    /// An [`Error::Io`] for `what`.
    pub(crate) fn io(what: impl Into<String>) -> impl FnOnce(io::Error) -> Self {
        let what = what.into();
        move |source| Self::Io { what, source }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason) | Self::Recipe(reason) | Self::Blocked(reason) => {
                f.write_str(reason)
            }
            Self::Specs(lines) => {
                write!(f, "a spec is refused:\n  {}", lines.join("\n  "))
            }
            Self::Drafts(lines) => {
                write!(f, "a draft cannot be rebuilt:\n  {}", lines.join("\n  "))
            }
            Self::Unlike(lines) => {
                write!(f, "a page is not like its draft:\n  {}", lines.join("\n  "))
            }
            Self::Audit(lines) => {
                write!(
                    f,
                    "a page of the app's has a fault:\n  {}",
                    lines.join("\n  ")
                )
            }
            Self::Drift(lines) => write!(
                f,
                "generated files differ from what `ignibyte regenerate` writes; run it:\n  {}",
                lines.join("\n  ")
            ),
            Self::Trace(lines) => write!(
                f,
                "the product model and the app differ:\n  {}",
                lines.join("\n  ")
            ),
            Self::Check { red, count } => write!(
                f,
                "check is red: {} ({} of {count} passed)",
                red.join(", "),
                count - red.len()
            ),
            Self::Io { what, source } => write!(f, "cannot {what}: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Refused(_)
            | Self::Specs(_)
            | Self::Drafts(_)
            | Self::Unlike(_)
            | Self::Audit(_)
            | Self::Drift(_)
            | Self::Trace(_)
            | Self::Recipe(_)
            | Self::Blocked(_)
            | Self::Check { .. } => None,
        }
    }
}
