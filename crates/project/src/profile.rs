//! What a person writes of an engine once, and how a release's document is made from it and
//! the release's own bytes.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;

use crate::document;
use crate::lock;
use crate::lock::Format;
use crate::marks::Mark;
use crate::provider::Build;
use crate::provider::Lock;
use crate::provider::MOST;
use crate::provider::Place;
use crate::provider::Provider;
use crate::provider::SCHEMA;
use crate::provider::Tool;
use crate::refusal::Refusal;
use crate::refusal::Word;
use crate::safe;

/// The most bytes a profile has.
const PROFILE: u64 = 1024 * 1024;

/// The most bytes a lock has.
pub(crate) const LOCK: u64 = 16 * 1024 * 1024;

/// An engine, as a person writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    engine: String,
    name: String,
    tool: Vec<Program>,
    lock: Rule,
    marks: Vec<Set>,
}

/// One of its programs.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    name: String,
    version: String,
    /// The package of the lock whose commit it is built from, when it is not the provider's.
    from: Option<String>,
}

/// Its lock, before any is read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    at: Place,
    path: String,
    format: Format,
    family: Vec<String>,
    source: Option<String>,
}

/// One whole set of marks.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    all: Vec<Mark>,
}

/// What a release's document is made from.
#[derive(Debug)]
pub struct Release<'given> {
    /// The engine's profile.
    pub profile: &'given Path,
    /// The commit it was built from.
    pub revision: &'given str,
    /// A lock of it: its own, or that of a project it made.
    pub lock: &'given Path,
    /// Each build that is here, by the program's name.
    pub builds: &'given [(String, PathBuf)],
    /// The system and the processor they are for.
    pub target: &'given str,
}

/// The document of `release`, as text.
///
/// # Errors
///
/// `usage` for a build of a program the profile has not or one given twice, `tool-missing`,
/// `lock-missing`, `packages-differ`, `malformed`, `unsafe-path`, for a document no reader would
/// take, and `unreadable`.
pub fn provider(release: &Release<'_>) -> Result<String, Refusal> {
    let what = release.profile.display().to_string();
    let missing =
        |word, path: &Path| Refusal::new(word, format!("{} is not there", path.display()));
    let bytes = safe::bytes(release.profile, PROFILE)?
        .ok_or_else(|| missing(Word::Usage, release.profile))?;
    let text = str::from_utf8(&bytes).map_err(|error| document::malformed(&what, &error))?;
    let its: Profile =
        toml::from_str(text).map_err(|error| document::malformed(&what, &error.message()))?;
    let bytes =
        safe::bytes(release.lock, LOCK)?.ok_or_else(|| missing(Word::LockMissing, release.lock))?;
    let mut lock = Lock {
        at: its.lock.at,
        path: its.lock.path,
        format: its.lock.format,
        sha256: match its.lock.at {
            Place::Project => None,
            Place::Provider => Some(safe::sha256(&bytes)),
        },
        family: its.lock.family,
        source: its.lock.source,
        packages: Vec::new(),
    };
    lock.packages = lock::packages(&lock, &bytes, &release.lock.display().to_string())?;
    let mut builds: BTreeMap<&str, &Path> = BTreeMap::new();
    for (name, path) in release.builds {
        if !its.tool.iter().any(|tool| tool.name == *name) || builds.insert(name, path).is_some() {
            return Err(Refusal::new(
                Word::Usage,
                format!("`{name}` is given twice, or is no program of {what}"),
            ));
        }
    }
    let mut tools = Vec::new();
    for tool in its.tool {
        let revision = match &tool.from {
            None => release.revision.to_owned(),
            Some(from) => lock
                .packages
                .iter()
                .find(|package| package.name == *from)
                .map(|package| package.digest.clone())
                .ok_or_else(|| {
                    document::malformed(&what, &format!("`{from}` is no package of the lock"))
                })?,
        };
        let build = match builds.get(tool.name.as_str()) {
            None => None,
            Some(path) => Some(Build {
                target: release.target.to_owned(),
                sha256: safe::sha256_of(path)?.ok_or_else(|| missing(Word::ToolMissing, path))?,
            }),
        };
        tools.push(Tool {
            name: tool.name,
            version: tool.version,
            revision,
            builds: build.into_iter().collect(),
        });
    }
    tools.sort_by(|one, other| one.name.cmp(&other.name));
    let its_document = Provider {
        schema: SCHEMA.to_owned(),
        engine: its.engine,
        name: its.name,
        revision: release.revision.to_owned(),
        tools,
        lock,
        marks: its.marks.into_iter().map(|set| set.all).collect(),
    };
    match its_document.fault() {
        Some(fault) => Err(document::malformed(&what, &fault)),
        None => document::text(&its_document, "the document", MOST),
    }
}
