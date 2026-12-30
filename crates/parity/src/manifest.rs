//! What an engine's comparison stood on, as [`crate::freeze`] writes it.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use serde::Deserialize;
use serde::Serialize;

use crate::digest;
use crate::error::Error;
use crate::profile::Absent;
use crate::profile::CASES;
use crate::profile::HELPERS;
use crate::profile::Listing;
use crate::profile::REST;

/// What a manifest says it is.
pub(crate) const SCHEMA: &str = "ignibyte.inputs/1";

/// How the name of a case's file ends.
pub(crate) const CASE: &str = ".spec.ts";

/// An engine's inputs, each by its hash. The same inputs give the same text: it holds no
/// time, host or absolute path.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// What it is, `ignibyte.inputs/1`.
    pub schema: String,
    /// The engine's name.
    pub engine: String,
    /// The day its cases are of, when they are not the engine's present ones.
    pub dated: Option<String>,
    /// The SHA-256 of the profile it was made by.
    pub profile: String,
    /// The SHA-256 of the manifest it was made beside. It is a link to that one alone,
    /// and says nothing of what that one was made beside.
    pub parent: Option<String>,
    /// The digest of everything its cases share.
    pub round: String,
    /// How many there are of each thing.
    pub counts: Vec<Count>,
    /// The inputs nobody has supplied.
    pub absent: Vec<Absent>,
    /// The files that declare a version.
    pub pins: Vec<Pin>,
    /// The repositories it was read from.
    pub repositories: Vec<Repository>,
    /// The case tree, by the names its files have in it.
    pub tree: Vec<Source>,
    /// The cases.
    pub cases: Vec<Case>,
}

/// How many there are of a thing: at the pinned commits, and in this manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Count {
    /// What is counted.
    pub name: String,
    /// The group it is counted in, or none for the case tree.
    pub group: Option<String>,
    /// The end of the names counted, or none for the case tree.
    pub suffix: Option<String>,
    /// How many the profile pins.
    pub pinned: usize,
    /// How many are here.
    pub found: usize,
}

/// A file that declares a version.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// What it declares.
    pub name: String,
    /// Its repository.
    pub repository: String,
    /// Its path there.
    pub path: String,
    /// The version it declares at the pinned commit.
    pub value: Option<String>,
    /// The SHA-256 of its bytes.
    pub sha256: String,
}

/// A repository, at the commit it was read at.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    /// Its name.
    pub name: String,
    /// The commit.
    pub commit: String,
    /// The commit's tree.
    pub tree: String,
    /// How much of it was read.
    pub listing: Listing,
    /// Its files by what they are for.
    pub groups: Vec<Group>,
    /// Its files of no group.
    pub rest: Rest,
    /// The commits of other repositories it names, each after its path.
    pub links: Vec<String>,
    /// The files that are not the commit's: local ones were put over it.
    pub local: Vec<String>,
}

/// Files that are for one thing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// What they are for.
    pub name: String,
    /// The digest of the list.
    pub digest: String,
    /// Each file, by its path.
    pub files: Vec<Entry>,
}

/// The files of no group, folded into one digest as a [`Group`]'s are.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rest {
    /// How many.
    pub files: usize,
    /// The digest of the list, which only the sources can give again.
    pub digest: String,
}

/// One file, written `<sha256> <mode> <path>`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Entry {
    /// The SHA-256 of its bytes.
    pub sha256: String,
    /// Its mode in Git.
    pub mode: String,
    /// Its path in its repository.
    pub path: String,
}

/// A file of the case tree.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Its name in the case tree.
    pub name: String,
    /// The repository it was read from.
    pub repository: String,
    /// Its path there.
    pub path: String,
    /// The SHA-256 of its bytes.
    pub sha256: String,
}

/// A case, with everything it reaches by its imports.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// The name of its file in the case tree.
    pub name: String,
    /// The digest of the hashes of its files.
    pub digest: String,
    /// Its file, and each one it reaches.
    pub files: Vec<String>,
    /// The packages they import, which a pin settles or the runtime has.
    pub packages: Vec<String>,
    /// The packages they import that nothing settles.
    pub unresolved: Vec<String>,
}

/// A manifest that was read, with the digest a child names it by.
#[derive(Debug)]
pub struct Read {
    /// What it says.
    pub manifest: Manifest,
    /// The SHA-256 of its text.
    pub sha256: String,
}

impl Manifest {
    /// The manifest at `path`, sound in itself: each digest and count is worked out again
    /// from what it lists. Whether its sources give it is [`crate::freeze::again`]'s.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be read, and [`Error::Manifest`] when it is no
    /// manifest or does not agree with itself.
    pub fn read(path: &Path) -> Result<Read, Error> {
        let bytes = fs::read(path).map_err(Error::io("read", path))?;
        let unsound = |fault: String| Error::Manifest {
            path: path.to_path_buf(),
            fault: format!("it is not sound: {fault}"),
        };
        let manifest: Self =
            serde_json::from_slice(&bytes).map_err(|error| unsound(error.to_string()))?;
        manifest.is_sound().map_err(unsound)?;
        if manifest.text().as_bytes() != bytes {
            return Err(unsound(
                "its text is not laid out as `freeze` lays one out".to_owned(),
            ));
        }
        Ok(Read {
            manifest,
            sha256: digest::of(&bytes),
        })
    }

    /// Its text, as it is written to a file.
    #[must_use]
    pub fn text(&self) -> String {
        // Every key is a string, so the only fault serde_json has cannot be.
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        format!("{text}\n")
    }

    /// The manifest with each digest and count worked out from what it lists.
    ///
    /// # Errors
    ///
    /// What is wrong, when a case names a file the tree does not list.
    pub fn sealed(mut self) -> Result<Self, String> {
        for repository in &mut self.repositories {
            for group in &mut repository.groups {
                group.digest = listed(&group.files);
            }
        }
        let hashes = self.hashes();
        let digests: Vec<String> = self
            .cases
            .iter()
            .map(|case| case.given(&hashes))
            .collect::<Result<_, _>>()?;
        let founds: Vec<usize> = self.counts.iter().map(|count| self.found(count)).collect();
        let cases = self.cases.iter_mut().zip(digests);
        for (case, digest) in cases {
            case.digest = digest;
        }
        let counts = self.counts.iter_mut().zip(founds);
        for (count, found) in counts {
            count.found = found;
        }
        self.round = round(&self.shared());
        Ok(self)
    }

    /// The digest of each thing the cases share, by its name.
    pub(crate) fn shared(&self) -> BTreeMap<String, String> {
        let mut shared = BTreeMap::new();
        for repository in &self.repositories {
            let name = &repository.name;
            if repository.listing != Listing::All {
                shared.insert(format!("{name}: tree"), repository.tree.clone());
            }
            for group in &repository.groups {
                shared.insert(format!("{name}: {}", group.name), group.digest.clone());
            }
            let rest = format!("{} {}", repository.rest.files, repository.rest.digest);
            shared.insert(format!("{name}: {REST}"), rest);
            shared.insert(format!("{name}: links"), folded(&repository.links));
        }
        for pin in &self.pins {
            shared.insert(format!("pin: {}", pin.name), pin.sha256.clone());
        }
        let tree = self
            .tree
            .iter()
            .map(|one| format!("{} {}", one.sha256, one.name));
        shared.insert("case tree".to_owned(), folded(tree));
        let cases = self.cases.iter().map(|one| {
            let (packages, unresolved) = (one.packages.join(" "), one.unresolved.join(" "));
            format!("{} {} [{packages}] [{unresolved}]", one.digest, one.name)
        });
        shared.insert("case list".to_owned(), folded(cases));
        let absent = self
            .absent
            .iter()
            .map(|one| format!("{}\t{}\t{}", one.name, one.why, one.owner));
        shared.insert("absent inputs".to_owned(), folded(absent));
        shared
    }

    /// Whether it agrees with itself, and else what does not.
    pub(crate) fn is_sound(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err(format!("its schema is `{}`, not `{SCHEMA}`", self.schema));
        }
        if self.cases.is_empty() {
            return Err("it has no case".to_owned());
        }
        self.is_formed()?;
        self.is_ordered()?;
        self.is_hashed()?;
        let hashes = self.hashes();
        for case in &self.cases {
            if case.given(&hashes)? != case.digest {
                return Err(format!(
                    "the files of the case `{}` do not give its digest: {}",
                    case.name,
                    case.files.join(", ")
                ));
            }
        }
        for repository in &self.repositories {
            for group in &repository.groups {
                if listed(&group.files) != group.digest {
                    return Err(format!(
                        "the files of the group `{}: {}` do not give its digest",
                        repository.name, group.name
                    ));
                }
            }
        }
        self.is_one_tree()?;
        for count in &self.counts {
            let found = self.found(count);
            if found != count.found {
                return Err(format!(
                    "it says {} {}, and lists {found}",
                    count.found, count.name
                ));
            }
        }
        if round(&self.shared()) != self.round {
            return Err("what its cases share does not give the digest of the round".to_owned());
        }
        Ok(())
    }

    /// Whether it has the parts every manifest has, each named once.
    fn is_formed(&self) -> Result<(), String> {
        once("count", self.counts.iter().map(|one| one.name.as_str()))?;
        once("pin", self.pins.iter().map(|one| one.name.as_str()))?;
        once(
            "absent input",
            self.absent.iter().map(|one| one.name.as_str()),
        )?;
        let repositories = self.repositories.iter().map(|one| one.name.as_str());
        once("repository", repositories.clone())?;
        for name in [CASES, HELPERS] {
            if !self.counts.iter().any(|one| one.name == name) {
                return Err(format!("it does not count its {name}"));
            }
        }
        for one in &self.repositories {
            if !digest::is_object(&one.commit) || !digest::is_object(&one.tree) {
                return Err(format!(
                    "`{}` has no whole id of its commit and tree",
                    one.name
                ));
            }
            if one.listing != Listing::All && one.files() + one.links.len() > 0 {
                return Err(format!("`{}` is not read whole, and lists files", one.name));
            }
            if !one.local.is_empty() && self.parent.is_none() {
                return Err("it has local changes, and names no parent".to_owned());
            }
        }
        let known: BTreeSet<&str> = repositories.collect();
        let of_pins = self.pins.iter().map(|one| &one.repository);
        let of_tree = self.tree.iter().map(|one| &one.repository);
        let mut named = of_pins.chain(of_tree);
        if let Some(other) = named.find(|one| !known.contains(one.as_str())) {
            return Err(format!(
                "it reads a file of `{other}`, which it does not list"
            ));
        }
        let mut paths = BTreeSet::new();
        for one in &self.tree {
            if !one.path.ends_with(&one.name) || !paths.insert((&one.repository, &one.path)) {
                return Err(format!(
                    "the file `{}` of the case tree cannot be `{}`",
                    one.name, one.path
                ));
            }
        }
        let cases: BTreeSet<&str> = self.cases.iter().map(|one| one.name.as_str()).collect();
        let specs = self.tree.iter().map(|one| one.name.as_str());
        let specs: BTreeSet<&str> = specs.filter(|name| name.ends_with(CASE)).collect();
        if cases != specs {
            return Err("its cases are not those of its case tree".to_owned());
        }
        Ok(())
    }

    /// Whether every list is in order, with nothing in it twice.
    fn is_ordered(&self) -> Result<(), String> {
        ordered(
            "file of the case tree",
            self.tree.iter().map(|one| &one.name),
        )?;
        ordered("case", self.cases.iter().map(|one| &one.name))?;
        for case in &self.cases {
            ordered("file of a case", case.files.iter())?;
            if !case.files.contains(&case.name) {
                return Err(format!(
                    "the case `{}` does not list its own file",
                    case.name
                ));
            }
        }
        for repository in &self.repositories {
            let mut paths = BTreeSet::new();
            for group in &repository.groups {
                ordered("file", group.files.iter().map(|one| &one.path))?;
                let twice = group.files.iter().find(|one| !paths.insert(&one.path));
                if let Some(twice) = twice {
                    return Err(format!("the file `{}` is in two groups", twice.path));
                }
            }
        }
        Ok(())
    }

    /// Whether everything that is to be a hash is written as one.
    fn is_hashed(&self) -> Result<(), String> {
        let mut hashes: Vec<&String> = vec![&self.profile, &self.round];
        hashes.extend(&self.parent);
        hashes.extend(self.pins.iter().map(|one| &one.sha256));
        hashes.extend(self.tree.iter().map(|one| &one.sha256));
        hashes.extend(self.repositories.iter().map(|one| &one.rest.digest));
        match hashes.iter().find(|one| !digest::is_one(one)) {
            Some(other) => Err(format!("`{other}` is no SHA-256")),
            None => Ok(()),
        }
    }

    /// Whether a file listed in two places has one hash.
    fn is_one_tree(&self) -> Result<(), String> {
        let mut files = BTreeMap::new();
        for repository in &self.repositories {
            for group in &repository.groups {
                for file in &group.files {
                    files.insert((&repository.name, &file.path), &file.sha256);
                }
            }
        }
        let sources = self
            .tree
            .iter()
            .map(|one| ((&one.repository, &one.path), &one.sha256));
        let pins = self
            .pins
            .iter()
            .map(|one| ((&one.repository, &one.path), &one.sha256));
        let again: Vec<_> = sources.chain(pins).collect();
        for (at, hash) in again {
            if files.get(&at).is_some_and(|listed| *listed != hash) {
                return Err(format!("the file `{}` of `{}` has two hashes", at.1, at.0));
            }
        }
        Ok(())
    }

    /// The hash of each file of the case tree, by its name.
    fn hashes(&self) -> BTreeMap<&str, &str> {
        self.tree
            .iter()
            .map(|one| (one.name.as_str(), one.sha256.as_str()))
            .collect()
    }

    /// How many there are of what `count` counts.
    fn found(&self, count: &Count) -> usize {
        match (&count.group, &count.suffix) {
            (Some(group), Some(suffix)) => self
                .repositories
                .iter()
                .flat_map(|one| &one.groups)
                .filter(|one| one.name == *group)
                .flat_map(|one| &one.files)
                .filter(|file| file.path.ends_with(suffix.as_str()))
                .count(),
            _ if count.name == CASES => self.cases.len(),
            _ if count.name == HELPERS => self.tree.len().saturating_sub(self.cases.len()),
            _ => 0,
        }
    }
}

impl Case {
    /// The digest its files give: that of the compact JSON of their hashes, by name.
    fn given(&self, hashes: &BTreeMap<&str, &str>) -> Result<String, String> {
        let mut files = BTreeMap::new();
        for file in &self.files {
            let hash = hashes.get(file.as_str()).ok_or_else(|| {
                format!(
                    "the case `{}` reaches `{file}`, which has no hash",
                    self.name
                )
            })?;
            files.insert(file.as_str(), *hash);
        }
        let text = serde_json::to_string(&files).map_err(|error| error.to_string())?;
        Ok(digest::of(text.as_bytes()))
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.sha256, self.mode, self.path)
    }
}

impl FromStr for Entry {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let mut words = text.splitn(3, ' ');
        match (words.next(), words.next(), words.next()) {
            (Some(sha256), Some(mode), Some(path)) if digest::is_one(sha256) => Ok(Self {
                sha256: sha256.to_owned(),
                mode: mode.to_owned(),
                path: path.to_owned(),
            }),
            _ => Err(format!("`{text}` is no `<sha256> <mode> <path>`")),
        }
    }
}

impl TryFrom<String> for Entry {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
    }
}

impl From<Entry> for String {
    fn from(entry: Entry) -> Self {
        entry.to_string()
    }
}

/// The digest of a list of files.
pub(crate) fn listed(files: &[Entry]) -> String {
    folded(files.iter().map(ToString::to_string))
}

/// The digest of lines, each with its end.
fn folded(lines: impl IntoIterator<Item = impl fmt::Display>) -> String {
    let text: String = lines.into_iter().map(|line| format!("{line}\n")).collect();
    digest::of(text.as_bytes())
}

/// The digest of everything the cases share.
fn round(shared: &BTreeMap<String, String>) -> String {
    folded(
        shared
            .iter()
            .map(|(name, digest)| format!("{name}\t{digest}")),
    )
}

/// Whether no name of `names` is there twice.
fn once<'name>(kind: &str, names: impl Iterator<Item = &'name str>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(format!("the {kind} `{name}` is there twice"));
        }
    }
    Ok(())
}

/// Whether `names` are in order, each once.
fn ordered<'name>(kind: &str, names: impl Iterator<Item = &'name String>) -> Result<(), String> {
    let mut before: Option<&String> = None;
    for name in names {
        if before.is_some_and(|before| before >= name) {
            return Err(format!(
                "the {kind} `{name}` is there twice, or out of its order"
            ));
        }
        before = Some(name);
    }
    Ok(())
}
