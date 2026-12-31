//! What is kept of what a run's tests saw, beside its record: `runs/<name>.seen.jsonl`.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde::Serialize;

/// A program that took part, by its bytes.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    /// Its name.
    pub name: String,
    /// What it says its version is; none when it says none.
    pub version: Option<String>,
    /// Its digest; none when it has no one file to take it of.
    pub hash: Option<String>,
}

/// One named thing that was tried.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tried {
    /// Its name, with no blank in it: `scenario:keep-notes/write-a-note`, or
    /// `audit:user:/notes`.
    pub name: String,
    /// Whether it held.
    pub held: bool,
    /// The digest of the file that says how it is tried; none when no file does.
    pub source: Option<String>,
    /// What was done and seen, in its own words, in order.
    pub steps: Vec<String>,
}

/// What the tests of one attempt saw, held or not.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Observation {
    /// The run.
    pub run: String,
    /// The attempt, as [`Log::attempt`](crate::Log::attempt) counts it.
    pub attempt: usize,
    /// The digest of the tree they ran on.
    pub tree: String,
    /// The hash of what was planned.
    pub promise: String,
    /// The programs that took part.
    pub programs: Vec<Program>,
    /// Each thing that was tried.
    pub tried: Vec<Tried>,
}

impl Observation {
    /// Whether something was tried, and all of it held.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.fault().is_none() && self.tried.iter().all(|one| one.held)
    }

    /// Why it shows nothing, whether it held or not; none when each thing it tried has a
    /// name of its own, and so does each program.
    #[must_use]
    pub fn fault(&self) -> Option<String> {
        if self.tried.is_empty() {
            return Some("nothing that is named was tried".to_owned());
        }
        if self.programs.is_empty() {
            return Some("no program is named".to_owned());
        }
        let tried = self.tried.iter().map(|one| &one.name);
        let programs = self.programs.iter().map(|one| &one.name);
        twice(tried).or_else(|| twice(programs))
    }
}

/// Why `names` name nothing: one is blank or has a blank, or stands twice.
fn twice<'name>(names: impl Iterator<Item = &'name String>) -> Option<String> {
    let mut met = BTreeSet::new();
    for name in names {
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Some(format!("`{name}` is no name"));
        }
        if !met.insert(name) {
            return Some(format!("`{name}` stands twice"));
        }
    }
    None
}
