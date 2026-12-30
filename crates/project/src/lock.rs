//! The engine's own packages in a lock.

use std::fmt;

use serde::Deserialize;
use serde::Deserializer;
use serde::Serialize;
use serde::de::MapAccess;
use serde::de::Visitor;

use crate::document;
use crate::provider::Lock;
use crate::refusal::Refusal;
use crate::refusal::Word;

/// How a lock is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Cargo's own.
    Cargo,
    /// A JSON object: each source's name, and its commit.
    Pins,
}

/// One package of the engine's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// Its version, in cargo's lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Its checksum in cargo's lock, and its commit among pins.
    pub digest: String,
}

/// Cargo's lock, as far as it is read here.
#[derive(Deserialize)]
struct Cargo {
    /// Each package it settles.
    #[serde(default, deserialize_with = "document::objects")]
    package: Vec<Entry>,
}

/// One package of cargo's lock.
#[derive(Deserialize)]
struct Entry {
    name: String,
    version: String,
    source: Option<String>,
    checksum: Option<String>,
}

/// Pins, in their order, with a name there twice refused.
struct Pins(Vec<(String, String)>);

impl<'de> Deserialize<'de> for Pins {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;

        impl<'de> Visitor<'de> for Read {
            type Value = Pins;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of names and commits")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Pins, A::Error> {
                let mut pins: Vec<(String, String)> = Vec::new();
                while let Some(pin) = map.next_entry()? {
                    pins.push(pin);
                }
                Ok(Pins(pins))
            }
        }

        deserializer.deserialize_map(Read)
    }
}

/// Whether `name` is of `family`: one of its names, or begins as one that ends in `*`.
pub(crate) fn is_of(family: &[String], name: &str) -> bool {
    family.iter().any(|one| match one.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => one == name,
    })
}

/// The refusal of a lock whose packages are not the release's.
fn differs(what: &str, why: &str) -> Refusal {
    Refusal::new(
        Word::PackagesDiffer,
        format!(
            "{what}: {why}; put the release's own packages back, or move the project to another \
             release on purpose"
        ),
    )
}

/// The packages of the engine's in the lock `bytes`, which `what` names, in order of name.
/// A package of the project's own is none of them.
///
/// # Errors
///
/// `malformed`, and `packages-differ` for one that is there twice or is not from the
/// engine's source.
pub(crate) fn packages(lock: &Lock, bytes: &[u8], what: &str) -> Result<Vec<Package>, Refusal> {
    let unread = |why: &dyn fmt::Display| {
        Refusal::new(
            Word::Malformed,
            format!("{what} is no lock of its kind: {why}; make it again with the engine's build"),
        )
    };
    let mut found = Vec::new();
    match lock.format {
        Format::Cargo => {
            let text = str::from_utf8(bytes).map_err(|error| unread(&error))?;
            let cargo: Cargo = toml::from_str(text).map_err(|error| unread(&error.message()))?;
            for entry in cargo.package {
                if !is_of(&lock.family, &entry.name) {
                    continue;
                }
                let Some(digest) = entry.checksum.filter(|_| entry.source == lock.source) else {
                    return Err(differs(
                        what,
                        &format!("`{}` is not from the engine's source", entry.name),
                    ));
                };
                found.push(Package {
                    name: entry.name,
                    version: Some(entry.version),
                    digest,
                });
            }
        }
        Format::Pins => {
            let Pins(pins) = serde_json::from_slice(bytes).map_err(|error| unread(&error))?;
            for (name, digest) in pins {
                if is_of(&lock.family, &name) {
                    found.push(Package {
                        name,
                        version: None,
                        digest,
                    });
                }
            }
        }
    }
    found.sort_by(|one, other| one.name.cmp(&other.name));
    for pair in found.windows(2) {
        if let [one, other] = pair
            && one.name == other.name
        {
            return Err(differs(what, &format!("`{}` is there twice", one.name)));
        }
    }
    Ok(found)
}

/// Holds the packages `found` in the lock to the release's.
///
/// # Errors
///
/// `packages-differ`, naming the first that is missing, extra or another.
pub(crate) fn hold(lock: &Lock, found: &[Package], what: &str) -> Result<(), Refusal> {
    for wanted in &lock.packages {
        match found.iter().find(|one| one.name == wanted.name) {
            None => return Err(differs(what, &format!("`{}` is missing", wanted.name))),
            Some(one) if one != wanted => {
                return Err(differs(
                    what,
                    &format!("`{}` is not the release's", wanted.name),
                ));
            }
            Some(_) => {}
        }
    }
    for one in found {
        if !lock.packages.iter().any(|wanted| wanted.name == one.name) {
            return Err(differs(
                what,
                &format!("`{}` is one the release has not", one.name),
            ));
        }
    }
    Ok(())
}
