//! `ignibyte.provider/1`: one release of an engine, told once from its bytes.

use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::document;
use crate::document::is_name;
use crate::document::is_ordered;
use crate::document::is_version;
use crate::lock::Format;
use crate::lock::Package;
use crate::lock::is_of;
use crate::marks::Mark;
use crate::refusal::Refusal;
use crate::refusal::Word;
use crate::safe;

/// The schema of a release's document.
pub(crate) const SCHEMA: &str = "ignibyte.provider/1";

/// The most bytes a release's document has.
pub(crate) const MOST: u64 = 1024 * 1024;

/// The longest source a package may be from.
const LONGEST: usize = 512;

/// How many digits a commit has.
pub(crate) const COMMIT: usize = 40;

/// How many digits a SHA-256 has.
pub(crate) const DIGEST: usize = 64;

/// One release of an engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    /// `ignibyte.provider/1`.
    pub schema: String,
    /// The engine's name.
    pub engine: String,
    /// The provider's name.
    pub name: String,
    /// The commit it was built from.
    pub revision: String,
    /// Its programs, in order of name.
    #[serde(deserialize_with = "document::objects")]
    pub tools: Vec<Tool>,
    /// Its lock.
    #[serde(deserialize_with = "document::object")]
    pub lock: Lock,
    /// How a project with no file is known for its own: each entry a set of marks, any one
    /// of which is enough when it is whole.
    #[serde(deserialize_with = "document::sets")]
    pub marks: Vec<Vec<Mark>>,
}

/// One program of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    /// Its name, which another engine's may have too.
    pub name: String,
    /// The version it prints.
    pub version: String,
    /// The commit it was built from.
    pub revision: String,
    /// Its builds, in order of target. A target with none has no claim made of it.
    #[serde(deserialize_with = "document::objects")]
    pub builds: Vec<Build>,
}

/// One build of a program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    /// The system and the processor, as `linux-x86_64`.
    pub target: String,
    /// The SHA-256 of its bytes.
    pub sha256: String,
}

/// Whose a lock is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Each project has its own.
    Project,
    /// The release has one, for all its projects.
    Provider,
}

/// A release's lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    /// Whose it is.
    #[serde(deserialize_with = "document::word")]
    pub at: Place,
    /// Where it is, in the project or in the provider's folder.
    pub path: String,
    /// How it is written.
    #[serde(deserialize_with = "document::word")]
    pub format: Format,
    /// The SHA-256 of its bytes, when it is the release's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// The names of the engine's packages. One that ends in `*` is each that begins so.
    pub family: Vec<String>,
    /// Where cargo has them from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The engine's packages, in order of name.
    #[serde(deserialize_with = "document::objects")]
    pub packages: Vec<Package>,
}

/// A release's document that was given, and the SHA-256 of its bytes.
#[derive(Debug, Clone)]
pub struct Known {
    /// The release.
    pub provider: Provider,
    /// The SHA-256 of the document.
    pub sha256: String,
}

impl Known {
    /// Reads the document at `path`.
    ///
    /// # Errors
    ///
    /// `provider-missing` when it is not there, `unknown-schema`, `malformed`,
    /// `unsafe-path` and `unreadable`.
    pub fn open(path: &Path) -> Result<Self, Refusal> {
        let Some(bytes) = safe::bytes(path, MOST)? else {
            return Err(Refusal::new(
                Word::ProviderMissing,
                format!(
                    "{} is not there; give the release's document",
                    path.display()
                ),
            ));
        };
        let what = path.display().to_string();
        let provider: Provider = document::read(&bytes, SCHEMA, &what)?;
        provider
            .fault()
            .map_or(Ok(()), |fault| Err(document::malformed(&what, &fault)))?;
        Ok(Self {
            provider,
            sha256: safe::sha256(&bytes),
        })
    }

    /// Whether both are of the same release.
    pub(crate) fn is_release_of(&self, other: &Self) -> bool {
        let of = |known: &Self| {
            let its = &known.provider;
            (its.engine.clone(), its.name.clone(), its.revision.clone())
        };
        of(self) == of(other)
    }
}

/// The documents `known`, each once.
///
/// # Errors
///
/// `provider-differs` when two of one release are not the same.
pub(crate) fn each_once(known: &[Known]) -> Result<Vec<&Known>, Refusal> {
    let mut kept: Vec<&Known> = Vec::new();
    for one in known {
        match kept.iter().find(|other| one.is_release_of(other)) {
            None => kept.push(one),
            Some(other) if other.sha256 == one.sha256 => {}
            Some(_) => {
                return Err(Refusal::new(
                    Word::ProviderDiffers,
                    format!(
                        "two documents say they are `{}` at {}, and they differ; give the one \
                         its owner published",
                        one.provider.name, one.provider.revision
                    ),
                ));
            }
        }
    }
    Ok(kept)
}

impl Provider {
    /// What of its values cannot be.
    pub(crate) fn fault(&self) -> Option<String> {
        if self.schema != SCHEMA {
            return Some(format!("`schema` is not `{SCHEMA}`"));
        }
        if !is_name(&self.engine) || !is_name(&self.name) {
            return Some("`engine` or `name` is no name".to_owned());
        }
        if !safe::is_hex(&self.revision, COMMIT) {
            return Some("`revision` is no whole commit".to_owned());
        }
        if self.tools.is_empty() || !is_ordered(self.tools.iter().map(|tool| tool.name.as_str())) {
            return Some("`tools` is empty, or not in order of name".to_owned());
        }
        self.tools
            .iter()
            .find_map(Tool::fault)
            .or_else(|| self.lock.fault())
            .or_else(|| self.marks_fault())
    }

    /// What of its marks cannot be.
    fn marks_fault(&self) -> Option<String> {
        if self.marks.is_empty() || self.marks.iter().any(Vec::is_empty) {
            return Some("`marks` has an empty set, or none".to_owned());
        }
        self.marks.iter().flatten().find_map(Mark::fault)
    }
}

impl Tool {
    /// What of its values cannot be.
    fn fault(&self) -> Option<String> {
        let builds = || self.builds.iter();
        let is_whole = is_name(&self.name)
            && is_version(&self.version)
            && safe::is_hex(&self.revision, COMMIT)
            && is_ordered(builds().map(|build| build.target.as_str()))
            && builds().all(|build| is_name(&build.target) && safe::is_hex(&build.sha256, DIGEST));
        (!is_whole).then(|| {
            format!(
                "the tool `{}` has a value that cannot be",
                self.name.escape_debug()
            )
        })
    }
}

impl Lock {
    /// What of its values cannot be.
    fn fault(&self) -> Option<String> {
        if !safe::is_below(&self.path) {
            return Some("`lock.path` is no path inside a folder".to_owned());
        }
        let is_hashed = match self.at {
            Place::Project => self.sha256.is_none(),
            Place::Provider => self
                .sha256
                .as_ref()
                .is_some_and(|sha256| safe::is_hex(sha256, DIGEST)),
        };
        if !is_hashed {
            return Some("`lock.sha256` is there for a provider's lock, and only then".to_owned());
        }
        let is_sourced = match self.format {
            Format::Cargo => self.source.as_ref().is_some_and(|source| {
                !source.is_empty() && source.len() <= LONGEST && !source.contains(char::is_control)
            }),
            Format::Pins => self.source.is_none(),
        };
        if !is_sourced {
            return Some("`lock.source` is there for cargo's lock, and only then".to_owned());
        }
        let is_family = !self.family.is_empty()
            && self
                .family
                .iter()
                .all(|one| one == "*" || is_name(one.strip_suffix('*').unwrap_or(one)));
        if !is_family {
            return Some("`lock.family` is empty, or has what is no name".to_owned());
        }
        let names = || self.packages.iter().map(|package| package.name.as_str());
        let is_packages = !self.packages.is_empty()
            && is_ordered(names())
            && names().all(|name| is_name(name) && is_of(&self.family, name))
            && self.packages.iter().all(|package| match self.format {
                Format::Cargo => {
                    package.version.as_deref().is_some_and(is_version)
                        && safe::is_hex(&package.digest, DIGEST)
                }
                Format::Pins => package.version.is_none() && safe::is_hex(&package.digest, COMMIT),
            });
        (!is_packages).then(|| {
            "`lock.packages` is empty, not in order of name, or has a value that cannot be"
                .to_owned()
        })
    }
}
