//! `ignibyte.project/1`: what a project says of itself, in `.ignibyte/project.json`.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::document;
use crate::document::is_name;
use crate::document::is_ordered;
use crate::document::is_version;
use crate::provider::COMMIT;
use crate::provider::DIGEST;
use crate::provider::Known;
use crate::provider::Place;
use crate::refusal::Refusal;
use crate::safe;

/// The schema of a project's file.
pub(crate) const SCHEMA: &str = "ignibyte.project/1";

/// The folder of a project's metadata, which an engine may keep its own in too.
pub(crate) const FOLDER: &str = ".ignibyte";

/// The file's name in it.
pub(crate) const FILE: &str = "project.json";

/// The file, by its path in the project.
pub(crate) const PATH: &str = ".ignibyte/project.json";

/// The most bytes it has.
pub(crate) const MOST: u64 = 64 * 1024;

/// Where the system gives random bytes.
const RANDOM: &str = "/dev/urandom";

/// How many digits each part of an id has.
const PARTS: [usize; 5] = [8, 4, 4, 4, 12];

/// What a project says of itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// `ignibyte.project/1`.
    pub schema: String,
    /// Its id, drawn once: a random UUID.
    pub id: String,
    /// The name of its engine.
    pub engine: String,
    /// The release it is of.
    #[serde(deserialize_with = "document::object")]
    pub provider: Recorded,
    /// The release's programs, in order of name.
    #[serde(deserialize_with = "document::objects")]
    pub tools: Vec<Named>,
    /// The lock it stands on.
    #[serde(deserialize_with = "document::object")]
    pub lock: Pinned,
}

/// The release a project is of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recorded {
    /// The provider's name.
    pub name: String,
    /// The commit it was built from.
    pub revision: String,
    /// The SHA-256 of its document.
    pub sha256: String,
}

/// A program, by the version it prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Named {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
}

/// A lock, by its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pinned {
    /// Whose it is.
    #[serde(deserialize_with = "document::word")]
    pub at: Place,
    /// Where it is.
    pub path: String,
    /// The SHA-256 of its bytes.
    pub sha256: String,
}

impl Project {
    /// A project of the release `known`, with the id `id`, on a lock of `sha256`.
    pub(crate) fn of(known: &Known, id: String, sha256: String) -> Self {
        let its = &known.provider;
        Self {
            schema: SCHEMA.to_owned(),
            id,
            engine: its.engine.clone(),
            provider: Recorded {
                name: its.name.clone(),
                revision: its.revision.clone(),
                sha256: known.sha256.clone(),
            },
            tools: its
                .tools
                .iter()
                .map(|tool| Named {
                    name: tool.name.clone(),
                    version: tool.version.clone(),
                })
                .collect(),
            lock: Pinned {
                at: its.lock.at,
                path: its.lock.path.clone(),
                sha256,
            },
        }
    }

    /// Reads a project's file from its `bytes`.
    ///
    /// # Errors
    ///
    /// `unknown-schema`, `unsafe-path` when its lock is outside, and `malformed`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Refusal> {
        let its: Self = document::read(bytes, SCHEMA, PATH)?;
        if !safe::is_below(&its.lock.path) {
            // The refusal a file at such a path would get.
            safe::place(Path::new(""), &its.lock.path)?;
        }
        match its.fault() {
            Some(fault) => Err(document::malformed(PATH, &fault)),
            None => Ok(its),
        }
    }

    /// The file's bytes.
    ///
    /// # Errors
    ///
    /// `malformed`, when a value cannot be told in JSON, and `unsafe-path`, when it would be
    /// larger than a reader takes.
    pub fn to_text(&self) -> Result<String, Refusal> {
        document::text(self, PATH, MOST)
    }

    /// What of its values cannot be.
    fn fault(&self) -> Option<&'static str> {
        if !is_id(&self.id) {
            return Some("`id` is no random UUID");
        }
        if !is_name(&self.engine) || !is_name(&self.provider.name) {
            return Some("`engine` or `provider.name` is no name");
        }
        if !safe::is_hex(&self.provider.revision, COMMIT)
            || !safe::is_hex(&self.provider.sha256, DIGEST)
            || !safe::is_hex(&self.lock.sha256, DIGEST)
        {
            return Some("a commit or a SHA-256 is not whole");
        }
        let is_tools = !self.tools.is_empty()
            && is_ordered(self.tools.iter().map(|tool| tool.name.as_str()))
            && self
                .tools
                .iter()
                .all(|tool| is_name(&tool.name) && is_version(&tool.version));
        (!is_tools).then_some("`tools` is empty, not in order of name, or has what is no version")
    }
}

/// Whether `text` is a random UUID, as [`draw`] writes one.
fn is_id(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    parts.len() == PARTS.len()
        && parts
            .iter()
            .zip(PARTS)
            .all(|(part, digits)| safe::is_hex(part, digits))
        && parts.get(2).is_some_and(|part| part.starts_with('4'))
        && parts
            .get(3)
            .is_some_and(|part| part.starts_with(['8', '9', 'a', 'b']))
}

/// Draws a new id: a UUID of version 4, from the system's random bytes.
///
/// # Errors
///
/// `unreadable`, when the system gives none.
pub(crate) fn draw() -> Result<String, Refusal> {
    let mut bytes = [0_u8; 16];
    let from = Path::new(RANDOM);
    File::open(from)
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(Refusal::io("read", from))?;
    let mut value = u128::from_be_bytes(bytes);
    // The version, 4, and the variant, binary 10.
    value = (value & !(0xf << 76)) | (0x4 << 76);
    value = (value & !(0x3 << 62)) | (0x2 << 62);
    let digits = safe::hex(&value.to_be_bytes());
    let mut rest = digits.as_str();
    let mut parts = Vec::new();
    for length in PARTS {
        let (part, after) = rest.split_at_checked(length).unwrap_or((rest, ""));
        parts.push(part);
        rest = after;
    }
    Ok(parts.join("-"))
}
