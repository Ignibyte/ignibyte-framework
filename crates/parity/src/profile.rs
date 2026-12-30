//! What an engine's comparison reads, as a person writes it.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::digest;
use crate::error::Error;

/// The group a file is in when the profile names none for it.
pub(crate) const REST: &str = "rest";

/// The counts every engine has, which the profile's own may not be named as.
pub(crate) const CASES: &str = "cases";

/// The files of the case tree that are no case.
pub(crate) const HELPERS: &str = "helpers";

/// An engine's inputs. It names each one that is given, and each one that is not.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// The engine's name.
    pub engine: String,
    /// Whether its manifest may be kept in a private place alone.
    #[serde(default)]
    pub private: bool,
    /// The day its cases are of, when they are not the engine's present ones.
    pub dated: Option<String>,
    /// How many cases its pinned commits have.
    pub cases: usize,
    /// How many files of the case tree are no case.
    pub helpers: usize,
    /// The files of the case tree every case stands on, imported or not.
    #[serde(default)]
    pub always: Vec<String>,
    /// The repositories it is read from.
    pub repository: Vec<Repository>,
    /// Where the case tree is read. A file of a later layer covers an earlier one's.
    pub layer: Vec<Layer>,
    /// Further counts that must hold.
    #[serde(default)]
    pub count: Vec<Count>,
    /// The files that declare a version, a lock among them.
    #[serde(default)]
    pub pin: Vec<Pin>,
    /// The packages a pin settles.
    #[serde(default)]
    pub package: Vec<Package>,
    /// The inputs nobody has supplied.
    #[serde(default)]
    pub absent: Vec<Absent>,
    /// The SHA-256 of the profile's file, which its manifests keep.
    #[serde(skip)]
    pub(crate) sha256: String,
}

/// One repository, at one commit.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    /// Its name, which `--repo`, `--at` and `--overlay` take.
    pub name: String,
    /// Its commit, whole.
    pub commit: String,
    /// The tree of that commit.
    pub tree: String,
    /// How much of it is read.
    pub listing: Listing,
    /// Whether it is the one the command is run in, when `--repo` names no other.
    #[serde(default)]
    pub here: bool,
    /// How many files it has, for one that is read whole.
    pub files: Option<usize>,
    /// Its files by what they are for. The first group that takes a file has it.
    #[serde(default)]
    pub group: Vec<Group>,
}

/// How much of a repository is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Listing {
    /// Every file: each is in a group or counted in the rest.
    All,
    /// The files of the case tree and the pins alone, beside its tree.
    Layers,
    /// None: its commit and its tree say all that is known.
    Identity,
}

/// Files of a repository that are for one thing.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// What they are for.
    pub name: String,
    /// The files, and the folders with a `/` at the end. An empty one is every file.
    pub paths: Vec<String>,
}

/// A folder the case tree is read from.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// The repository.
    pub repository: String,
    /// The folder in it, with a `/` at the end.
    pub path: String,
}

/// How many files of a group end so.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Count {
    /// What they are.
    pub name: String,
    /// The group.
    pub group: String,
    /// The end of their names.
    pub suffix: String,
    /// How many the pinned commits have.
    pub files: usize,
}

/// A file that declares a version.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// What it declares.
    pub name: String,
    /// The repository.
    pub repository: String,
    /// The file in it.
    pub path: String,
    /// The version, which the file must have in its text at every commit.
    pub value: Option<String>,
}

/// A package the cases import.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// The [`Pin`] whose file must name it at every commit.
    pub pin: String,
}

/// An input nobody has supplied.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Absent {
    /// What it is.
    pub name: String,
    /// Why it is not here.
    pub why: String,
    /// The ticket that is to bring it.
    pub owner: String,
}

impl Profile {
    /// The profile at `path`.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be read, and [`Error::Profile`] when it is no profile
    /// or says two things that cannot both be.
    pub fn read(path: &Path) -> Result<Self, Error> {
        let bytes = fs::read(path).map_err(Error::io("read", path))?;
        let text = str::from_utf8(&bytes)
            .map_err(|error| Error::Profile(format!("{}: {error}", path.display())))?;
        let mut profile: Self = toml::from_str(text)
            .map_err(|error| Error::Profile(format!("{}: {error}", path.display())))?;
        profile.sha256 = digest::of(&bytes);
        profile.agrees().map_err(Error::Profile)?;
        Ok(profile)
    }

    /// The repository named `name`.
    pub(crate) fn repository(&self, name: &str) -> Option<&Repository> {
        self.repository.iter().find(|one| one.name == name)
    }

    /// Whether what it says agrees, and else what does not.
    fn agrees(&self) -> Result<(), String> {
        once("repository", self.repository.iter().map(|one| &one.name))?;
        once("pin", self.pin.iter().map(|one| &one.name))?;
        once("package", self.package.iter().map(|one| &one.name))?;
        once("absent input", self.absent.iter().map(|one| &one.name))?;
        once("count", self.count.iter().map(|one| &one.name))?;
        if self.cases == 0 || self.layer.is_empty() {
            return Err("it has no case".to_owned());
        }
        for repository in &self.repository {
            repository.agrees()?;
        }
        for layer in &self.layer {
            match self.repository(&layer.repository) {
                Some(one) if one.listing != Listing::Identity && layer.path.ends_with('/') => {}
                _ => return Err(format!("no layer can be read at `{}`", layer.path)),
            }
        }
        for pin in &self.pin {
            if self.repository(&pin.repository).is_none() {
                return Err(format!("the pin `{}` is in no repository", pin.name));
            }
        }
        for package in &self.package {
            if !self.pin.iter().any(|pin| pin.name == package.pin) {
                return Err(format!("the package `{}` has no pin", package.name));
            }
        }
        let groups: BTreeSet<&str> = self.groups().collect();
        for count in &self.count {
            if count.name == CASES
                || count.name == HELPERS
                || !groups.contains(count.group.as_str())
            {
                return Err(format!("the count `{}` is of no group", count.name));
            }
        }
        let pins = self.pin.iter().map(|one| one.name.as_str());
        let given: BTreeSet<&str> = groups.iter().copied().chain(pins).collect();
        match self
            .absent
            .iter()
            .find(|one| given.contains(one.name.as_str()))
        {
            Some(both) => Err(format!("`{}` is both given and absent", both.name)),
            None => Ok(()),
        }
    }

    /// The names of every repository's groups.
    fn groups(&self) -> impl Iterator<Item = &str> {
        self.repository
            .iter()
            .flat_map(|one| one.group.iter().map(|group| group.name.as_str()))
    }
}

impl Repository {
    /// Whether what it says agrees, and else what does not.
    fn agrees(&self) -> Result<(), String> {
        let name = &self.name;
        for id in [&self.commit, &self.tree] {
            if !digest::is_object(id) {
                return Err(format!("`{name}`: `{id}` is not the whole id of an object"));
            }
        }
        once("group", self.group.iter().map(|one| &one.name))?;
        if self.group.iter().any(|one| one.name == REST) {
            return Err(format!("`{name}`: no group is named `{REST}`"));
        }
        if self.listing != Listing::All && !(self.group.is_empty() && self.files.is_none()) {
            return Err(format!(
                "`{name}` is not read whole, so it has no groups and no count"
            ));
        }
        Ok(())
    }

    /// The group of the file at `path`, or [`REST`].
    pub(crate) fn group(&self, path: &str) -> &str {
        self.group
            .iter()
            .find(|group| group.paths.iter().any(|one| takes(one, path)))
            .map_or(REST, |group| group.name.as_str())
    }
}

/// Whether `given`, a file or a folder with a `/` at its end, takes in `path`.
fn takes(given: &str, path: &str) -> bool {
    given == path || ((given.is_empty() || given.ends_with('/')) && path.starts_with(given))
}

/// Whether no name of `names` is there twice, or is empty.
fn once<'name>(kind: &str, names: impl Iterator<Item = &'name String>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for name in names {
        if name.is_empty() || !seen.insert(name) {
            return Err(format!("the {kind} `{name}` is named twice, or not at all"));
        }
    }
    Ok(())
}
