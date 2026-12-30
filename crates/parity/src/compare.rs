//! Which cases of one manifest lost their inputs in another. It reads no file.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;

use crate::error::Error;
use crate::manifest::Case;
use crate::manifest::Manifest;
use crate::manifest::Read;

/// How the two manifests were come by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Both were made again from their sources, and are the same.
    Again,
    /// Only what they say was read. That they agree with themselves is all that is known.
    Alone,
}

/// What becomes of a result that was taken on the old manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Word {
    /// Everything it stood on is the same, and nothing is unknown.
    Current,
    /// Its own files are the same. Something it shares with the others is not, or is
    /// unknown, so it may not be used.
    Held,
    /// One of its own files is another now.
    Stale,
    /// The old manifest has no such case.
    New,
    /// The new manifest has no such case.
    Gone,
}

/// The words, in the order they are counted.
const WORDS: [Word; 5] = [
    Word::Current,
    Word::Held,
    Word::Stale,
    Word::New,
    Word::Gone,
];

/// One case's word, with what is its own of the reason.
#[derive(Debug, PartialEq, Eq)]
pub struct Verdict {
    /// The case.
    pub case: String,
    /// The word.
    pub word: Word,
    /// Its own files that differ, and its own packages that nothing settles.
    pub why: Vec<String>,
}

/// What came of comparing two manifests.
#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    /// Each case, by its name.
    pub verdicts: Vec<Verdict>,
    /// Why no case that is the same is current: what differs, or is unknown, for all.
    pub shared: Vec<String>,
    /// The counts that are not the pinned ones.
    pub counts: Vec<String>,
}

/// What becomes of each case's results, taken on `old`, on `new`.
///
/// # Errors
///
/// [`Error::Pair`] when the two are not of one engine and one profile, or `new` neither
/// is `old` nor names it as its parent.
pub fn compare(old: &Read, new: &Read, reading: Reading) -> Result<Comparison, Error> {
    are_kin(old, new)?;
    let (before, after) = (&old.manifest, &new.manifest);
    let shared = shared(before, after, reading);
    let was: BTreeMap<&str, &Case> = by_name(before);
    let is: BTreeMap<&str, &Case> = by_name(after);
    let names: BTreeSet<&str> = was.keys().chain(is.keys()).copied().collect();
    let verdicts = names
        .into_iter()
        .map(|name| match (was.get(name), is.get(name)) {
            (Some(was), Some(is)) => {
                let mut why = differing(was, is, before, after);
                let word = if was.digest != is.digest {
                    Word::Stale
                } else if shared.is_empty() {
                    Word::Current
                } else {
                    Word::Held
                };
                let unresolved: BTreeSet<&String> =
                    was.unresolved.iter().chain(&is.unresolved).collect();
                why.extend(unresolved.iter().map(|one| format!("unresolved `{one}`")));
                verdict(name, word, why)
            }
            (None, _) => verdict(name, Word::New, Vec::new()),
            (_, None) => verdict(name, Word::Gone, Vec::new()),
        })
        .collect();
    let counts = after.counts.iter().filter(|one| one.pinned != one.found);
    Ok(Comparison {
        verdicts,
        shared,
        counts: counts
            .map(|one| format!("{} pinned {}, found {}", one.name, one.pinned, one.found))
            .collect(),
    })
}

impl Comparison {
    /// Whether every case is current.
    #[must_use]
    pub fn is_current(&self) -> bool {
        self.verdicts.iter().all(|one| one.word == Word::Current)
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Current => "current",
            Self::Held => "held",
            Self::Stale => "stale",
            Self::New => "new",
            Self::Gone => "gone",
        })
    }
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for one in &self.verdicts {
            write!(f, "{} {}", one.word, one.case)?;
            if !one.why.is_empty() {
                write!(f, ": {}", one.why.join(", "))?;
            }
            writeln!(f)?;
        }
        for reason in &self.shared {
            writeln!(f, "shared: {reason}")?;
        }
        for count in &self.counts {
            writeln!(f, "count: {count}")?;
        }
        let told: Vec<String> = WORDS
            .iter()
            .map(|word| {
                let cases = self.verdicts.iter().filter(|one| one.word == *word);
                format!("{} {word}", cases.count())
            })
            .collect();
        writeln!(f, "compare: {}", told.join(", "))
    }
}

/// Whether the two are of one engine and one profile, and `new` is `old` or its child.
fn are_kin(old: &Read, new: &Read) -> Result<(), Error> {
    let (before, after) = (&old.manifest, &new.manifest);
    if before.engine != after.engine {
        return Err(Error::Pair(format!(
            "one is of the engine `{}`, the other of `{}`",
            before.engine, after.engine
        )));
    }
    if before.profile != after.profile {
        return Err(Error::Pair("they were made by two profiles".to_owned()));
    }
    if old.sha256 != new.sha256 && after.parent.as_ref() != Some(&old.sha256) {
        return Err(Error::Pair(
            "the second does not name the first as its parent".to_owned(),
        ));
    }
    Ok(())
}

/// Why no case may be current, whatever its own files are.
fn shared(before: &Manifest, after: &Manifest, reading: Reading) -> Vec<String> {
    let mut reasons = Vec::new();
    let (was, is) = (before.shared(), after.shared());
    let names: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
    let (old_files, new_files) = (files(before), files(after));
    for name in names {
        if was.get(name) != is.get(name) {
            let changed = changed(old_files.get(name), new_files.get(name));
            reasons.push(match changed.as_slice() {
                [] => format!("{name} differs"),
                _ => format!("{name} differs ({})", changed.join(", ")),
            });
        }
    }
    let absent: BTreeSet<String> = before
        .absent
        .iter()
        .chain(&after.absent)
        .map(|one| format!("{} is absent ({})", one.name, one.owner))
        .collect();
    reasons.extend(absent);
    // The cases share one run, so what one of them reaches holds the others too.
    let cases = before.cases.iter().chain(&after.cases);
    let unresolved: BTreeSet<&String> = cases.flat_map(|one| &one.unresolved).collect();
    reasons.extend(
        unresolved
            .iter()
            .map(|one| format!("`{one}` is unresolved")),
    );
    if before.has_local() || after.has_local() {
        reasons.push("local changes, which cannot be read again".to_owned());
    } else if reading == Reading::Alone {
        reasons.push("sources not read again".to_owned());
    }
    reasons
}

/// The hash of each file of each group, by the name [`Manifest::shared`] gives the group.
fn files(manifest: &Manifest) -> BTreeMap<String, BTreeMap<&str, String>> {
    let mut files = BTreeMap::new();
    for repository in &manifest.repositories {
        for group in &repository.groups {
            let listed = group
                .files
                .iter()
                .map(|file| (file.path.as_str(), format!("{} {}", file.sha256, file.mode)))
                .collect();
            files.insert(format!("{}: {}", repository.name, group.name), listed);
        }
    }
    files
}

/// The paths that are not the same in the two.
fn changed(
    was: Option<&BTreeMap<&str, String>>,
    is: Option<&BTreeMap<&str, String>>,
) -> Vec<String> {
    let (Some(was), Some(is)) = (was, is) else {
        return Vec::new();
    };
    let paths: BTreeSet<&&str> = was.keys().chain(is.keys()).collect();
    paths
        .into_iter()
        .filter(|path| was.get(**path) != is.get(**path))
        .map(|path| (*path).to_owned())
        .collect()
}

/// The files of a case that differ, one it reaches in one manifest alone among them.
fn differing(was: &Case, is: &Case, before: &Manifest, after: &Manifest) -> Vec<String> {
    let hash = |manifest: &Manifest, case: &Case, file: &String| {
        let source = manifest.tree.iter().find(|one| one.name == *file)?;
        case.files.contains(file).then(|| source.sha256.clone())
    };
    let files: BTreeSet<&String> = was.files.iter().chain(&is.files).collect();
    files
        .into_iter()
        .filter(|file| hash(before, was, file) != hash(after, is, file))
        .cloned()
        .collect()
}

/// The cases of `manifest`, by name.
fn by_name(manifest: &Manifest) -> BTreeMap<&str, &Case> {
    manifest
        .cases
        .iter()
        .map(|case| (case.name.as_str(), case))
        .collect()
}

/// The verdict on `case`.
fn verdict(case: &str, word: Word, why: Vec<String>) -> Verdict {
    Verdict {
        case: case.to_owned(),
        word,
        why,
    }
}
