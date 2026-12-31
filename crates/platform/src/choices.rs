//! `platform.json`: what an installation is, and what was chosen in it.

use std::fmt::Display;
use std::str::FromStr;

use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::is_hex;
use serde::Deserialize;
use serde::Deserializer;
use serde::Serialize;
use serde::de::Error;

/// The schema of the file.
const SCHEMA: &str = "ignibyte.platform/1";

/// The most bytes the file has, for a reader and so for a writer.
pub(crate) const MOST: u64 = 1024 * 1024;

/// How many digits a commit has.
const COMMIT: usize = 40;

/// How many digits a SHA-256 has, and the longest name.
const DIGEST: usize = 64;

/// Which browser an agent's work is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Browser {
    /// The agent's own.
    Agent,
    /// None is opened: the address is said, and the person opens it.
    Manual,
    /// The system's.
    System,
}

impl Browser {
    /// Each, by its name.
    pub const NAMES: [&str; 3] = ["agent", "manual", "system"];

    /// Its name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Manual => "manual",
            Self::System => "system",
        }
    }
}

impl FromStr for Browser {
    type Err = Refusal;

    fn from_str(name: &str) -> Result<Self, Refusal> {
        match name {
            "agent" => Ok(Self::Agent),
            "manual" => Ok(Self::Manual),
            "system" => Ok(Self::System),
            _ => Err(Refusal::new(
                Word::Usage,
                format!(
                    "`{}` is no browser; choose `{}`",
                    name.escape_debug(),
                    Self::NAMES.join("`, `")
                ),
            )),
        }
    }
}

/// The release that an engine's new projects are made by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Chosen {
    /// The engine.
    pub(crate) engine: String,
    /// The release, by its commit.
    pub(crate) release: String,
}

/// A release of an engine that is not the command's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Other {
    /// The engine.
    pub(crate) engine: String,
    /// The release, by its commit.
    pub(crate) release: String,
    /// The SHA-256 of its document.
    pub(crate) document: String,
    /// The SHA-256 of its adapter, once it has one.
    pub(crate) adapter: Option<String>,
}

/// What `platform.json` says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Choices {
    /// `ignibyte.platform/1`.
    schema: String,
    /// The SHA-256 of the command that was installed.
    pub(crate) program: String,
    /// The browser, once one was chosen.
    #[serde(deserialize_with = "browser")]
    pub(crate) browser: Option<Browser>,
    /// What each engine's new projects are made by, in order of engine.
    #[serde(deserialize_with = "ignibyte_project::objects")]
    pub(crate) chosen: Vec<Chosen>,
    /// The releases of other engines, in order of engine and commit.
    #[serde(deserialize_with = "ignibyte_project::objects")]
    pub(crate) others: Vec<Other>,
}

/// Reads the browser. By itself serde takes `{"agent": null}` for one too.
fn browser<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Browser>, D::Error> {
    let name: Option<String> = Option::deserialize(deserializer)?;
    name.map(|name| name.parse().map_err(D::Error::custom))
        .transpose()
}

/// Whether `text` can be an engine's name, which is a folder's here.
fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text.len() <= DIGEST
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Choices {
    /// Those of a new installation of the command `program`.
    pub(crate) fn new(program: String) -> Self {
        Self {
            schema: SCHEMA.to_owned(),
            program,
            browser: None,
            chosen: Vec::new(),
            others: Vec::new(),
        }
    }

    /// Reads `bytes`, which are of the file `what`.
    ///
    /// # Errors
    ///
    /// `unknown-schema` and `malformed`.
    pub(crate) fn read(bytes: &[u8], what: &impl Display) -> Result<Self, Refusal> {
        /// The one field that is read before any other.
        #[derive(Deserialize)]
        struct Head {
            schema: String,
        }
        let malformed = |why: &dyn Display| {
            Refusal::new(
                Word::Malformed,
                format!("{what} is not as this command writes it: {why}; restore it"),
            )
        };
        // By itself serde takes a list of the values for an object too.
        if bytes.first() != Some(&b'{') {
            return Err(malformed(&"it is no JSON object"));
        }
        let head: Head = serde_json::from_slice(bytes).map_err(|error| malformed(&error))?;
        if head.schema != SCHEMA {
            return Err(Refusal::new(
                Word::UnknownSchema,
                format!(
                    "{what} is `{}`, and this command knows `{SCHEMA}` alone",
                    head.schema.escape_debug()
                ),
            ));
        }
        let its: Self = serde_json::from_slice(bytes).map_err(|error| malformed(&error))?;
        let is_whole = is_hex(&its.program, DIGEST)
            && its
                .chosen
                .iter()
                .all(|one| is_name(&one.engine) && is_hex(&one.release, COMMIT))
            && its.others.iter().all(|one| {
                is_name(&one.engine)
                    && is_hex(&one.release, COMMIT)
                    && is_hex(&one.document, DIGEST)
                    && one
                        .adapter
                        .as_ref()
                        .is_none_or(|sha256| is_hex(sha256, DIGEST))
            })
            && its
                .chosen
                .is_sorted_by(|one, next| one.engine < next.engine)
            && its.others.is_sorted_by(|one, next| {
                (&one.engine, &one.release) < (&next.engine, &next.release)
            });
        if is_whole {
            Ok(its)
        } else {
            Err(malformed(&"a value cannot be, or is out of its order"))
        }
    }

    /// The file's text, which a reader would take.
    ///
    /// # Errors
    ///
    /// `unsafe-path` when it is longer than one reads.
    pub(crate) fn to_text(&self) -> Result<String, Refusal> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| Refusal::new(Word::Malformed, error.to_string()))?
            + "\n";
        if u64::try_from(text.len()).is_ok_and(|length| length <= MOST) {
            return Ok(text);
        }
        Err(Refusal::new(
            Word::UnsafePath,
            format!(
                "the installation's choices would have {} bytes, and no more than {MOST} are \
                 read; nothing was written, so use another folder for more releases",
                text.len()
            ),
        ))
    }

    /// The release that new projects of `engine` are made by.
    pub(crate) fn release_of(&self, engine: &str) -> Option<&str> {
        let its = self.chosen.iter().find(|one| one.engine == engine)?;
        Some(&its.release)
    }

    /// The engines that have a release here.
    pub(crate) fn engines(&self) -> impl Iterator<Item = &str> {
        self.chosen.iter().map(|one| one.engine.as_str())
    }

    /// Whether the release `release` of `engine` could make a project: one with no adapter
    /// cannot.
    pub(crate) fn may_make(&self, engine: &str, release: &str) -> bool {
        !self
            .others
            .iter()
            .any(|one| one.engine == engine && one.release == release && one.adapter.is_none())
    }

    /// Makes new projects of `engine` by `release` from now on.
    pub(crate) fn choose(&mut self, engine: &str, release: &str) {
        self.chosen.retain(|one| one.engine != engine);
        self.chosen.push(Chosen {
            engine: engine.to_owned(),
            release: release.to_owned(),
        });
        self.chosen
            .sort_by(|one, next| one.engine.cmp(&next.engine));
    }

    /// Takes in the release `release` of `engine`, `other` when that is not the command's own. It
    /// makes the engine's new projects when no release that could does yet.
    pub(crate) fn install(&mut self, engine: &str, release: &str, other: Option<&Other>) {
        if let Some(other) = other {
            let of = |one: &Other| (one.engine.clone(), one.release.clone());
            let mut other = other.clone();
            // An adapter that was installed stays when the same release comes without one.
            let there = self.others.iter().find(|one| of(one) == of(&other));
            other.adapter = other
                .adapter
                .or_else(|| there.and_then(|there| there.adapter.clone()));
            self.others.retain(|one| of(one) != of(&other));
            self.others.push(other);
            self.others.sort_by_key(of);
        }
        let chosen = self.release_of(engine);
        if chosen.is_none_or(|chosen| !self.may_make(engine, chosen)) {
            self.choose(engine, release);
        }
    }
}
