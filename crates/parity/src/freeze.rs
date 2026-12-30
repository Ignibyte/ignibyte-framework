//! Makes a manifest from the sources a profile names.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use crate::digest;
use crate::error::Error;
use crate::git;
use crate::imports;
use crate::manifest;
use crate::manifest::Case;
use crate::manifest::Count;
use crate::manifest::Entry;
use crate::manifest::Group;
use crate::manifest::Manifest;
use crate::manifest::Pin;
use crate::manifest::Read;
use crate::manifest::Repository;
use crate::manifest::Rest;
use crate::manifest::Source;
use crate::overlay;
use crate::profile;
use crate::profile::CASES;
use crate::profile::HELPERS;
use crate::profile::Listing;
use crate::profile::Profile;
use crate::profile::REST;

pub use crate::git::Places;

/// How the files of a case tree end.
const SCRIPT: &str = ".ts";

/// What a package of the runtime begins with.
const RUNTIME: &str = "node:";

/// What is frozen beside the pinned commits.
#[derive(Debug, Default)]
pub struct Later {
    /// The commit of each repository `--at` names.
    pub at: BTreeMap<String, String>,
    /// The folder of local files of each repository `--overlay` names.
    pub overlays: BTreeMap<String, PathBuf>,
    /// The manifest it is made beside.
    pub parent: Option<PathBuf>,
}

/// A repository as it was read.
struct Held<'profile> {
    /// What the profile says of it.
    given: &'profile profile::Repository,
    /// The commit.
    commit: String,
    /// The commit's tree.
    tree: String,
    /// Its files, by their paths.
    files: BTreeMap<String, File>,
    /// The commits of other repositories it names.
    links: Vec<String>,
    /// The files that local ones were put over.
    local: Vec<String>,
}

/// A file as it was read.
struct File {
    /// Its mode in Git.
    mode: String,
    /// Its bytes.
    bytes: Vec<u8>,
}

/// The manifest of `profile` at its pinned commits, or at the ones `later` names.
///
/// A later one needs the manifest it is made beside, which is made again from the
/// sources first and must be the same.
///
/// # Errors
///
/// An [`Error`] when a source is not here, when what the profile pins does not hold at
/// its commits, when an import cannot be followed, or when `later` does not hold.
pub fn freeze(profile: &Profile, places: &Places, later: &Later) -> Result<Manifest, Error> {
    let pinned = pinned(profile, places)?;
    let is_later = !later.at.is_empty() || !later.overlays.is_empty();
    let Some(parent) = &later.parent else {
        if is_later {
            return Err(Error::Revision(
                "a later revision, or local changes, need the manifest they are made beside: --parent <manifest>"
                    .to_owned(),
            ));
        }
        return Ok(pinned);
    };
    if !is_later {
        return Err(Error::Revision(
            "the pinned commits have no parent: name a later one with --at, or local changes with --overlay"
                .to_owned(),
        ));
    }
    let names: Vec<&String> = later.at.keys().chain(later.overlays.keys()).collect();
    if let Some(other) = names.iter().find(|name| profile.repository(name).is_none()) {
        return Err(Error::Revision(format!(
            "the profile has no repository `{other}`"
        )));
    }
    let read = Manifest::read(parent)?;
    again(&read, parent, profile, places)?;
    let mut revisions = BTreeMap::new();
    for (name, given) in &later.at {
        let is_here = profile.repository(name).is_some_and(|one| one.here);
        let commit = places.repository(name, is_here)?.commit(given)?;
        revisions.insert(name.clone(), commit);
    }
    let made = made(
        profile,
        places,
        &revisions,
        &later.overlays,
        Some(read.sha256),
    )?;
    if is_pinned(&made, profile) {
        return Err(Error::Revision(
            "--at names the pinned commits, which are no later revision".to_owned(),
        ));
    }
    Ok(made)
}

/// Makes the manifest `read`, of the file `path`, again from its sources, and holds it
/// to them byte for byte.
///
/// A later revision must name a parent. The name is taken as it is: that the parent is
/// sound, or is there at all, is not shown by this.
///
/// # Errors
///
/// [`Error::Pair`] when the profile is not the one it was made by, [`Error::Manifest`]
/// when it has local changes, which nobody can read again, or differs from what its
/// sources give, and what [`freeze()`] says of a source that is not here.
pub fn again(read: &Read, path: &Path, profile: &Profile, places: &Places) -> Result<(), Error> {
    let manifest = &read.manifest;
    if manifest.engine != profile.engine || manifest.profile != profile.sha256 {
        return Err(Error::Pair(format!(
            "{} is of the engine `{}` by another profile than the one given, of `{}`",
            path.display(),
            manifest.engine,
            profile.engine
        )));
    }
    let differs = |fault: &str| Error::Manifest {
        path: path.to_path_buf(),
        fault: fault.to_owned(),
    };
    if manifest.has_local() {
        return Err(differs("it has local changes, which cannot be read again"));
    }
    if manifest.parent.is_none() && !is_pinned(manifest, profile) {
        return Err(differs("it is of a later revision, and names no parent"));
    }
    let made = if is_pinned(manifest, profile) {
        pinned(profile, places)?
    } else {
        let commits = manifest
            .repositories
            .iter()
            .map(|one| (one.name.clone(), one.commit.clone()))
            .collect();
        let parent = manifest.parent.clone();
        made(profile, places, &commits, &BTreeMap::new(), parent)?
    };
    if made != *manifest {
        return Err(differs("it is not what its sources give"));
    }
    Ok(())
}

/// Whether `manifest` is of the commits `profile` pins, with no local changes.
fn is_pinned(manifest: &Manifest, profile: &Profile) -> bool {
    let is_same = |one: &Repository| {
        profile
            .repository(&one.name)
            .is_some_and(|given| given.commit == one.commit)
    };
    !manifest.has_local() && manifest.repositories.iter().all(is_same)
}

/// The manifest of the pinned commits, whose counts are the pinned ones.
fn pinned(profile: &Profile, places: &Places) -> Result<Manifest, Error> {
    let nothing = BTreeMap::new();
    let made = made(profile, places, &nothing, &BTreeMap::new(), None)?;
    if let Some(other) = made.counts.iter().find(|one| one.pinned != one.found) {
        return Err(Error::Profile(format!(
            "it pins {} {}, and its commits have {}",
            other.pinned, other.name, other.found
        )));
    }
    for given in &profile.repository {
        let found = made.repositories.iter().find(|one| one.name == given.name);
        let found = found.map_or(0, Repository::files);
        if given.files.is_some_and(|files| files != found) {
            return Err(Error::Profile(format!(
                "it pins {} files in `{}`, and its commit has {found}",
                given.files.unwrap_or_default(),
                given.name
            )));
        }
    }
    Ok(made)
}

/// The manifest of `profile` at `revisions`, or at the pinned commit of a repository they
/// do not name, with `overlays` put over them.
fn made(
    profile: &Profile,
    places: &Places,
    revisions: &BTreeMap<String, String>,
    overlays: &BTreeMap<String, PathBuf>,
    parent: Option<String>,
) -> Result<Manifest, Error> {
    let mut folders = places.folders.keys();
    if let Some(other) = folders.find(|name| profile.repository(name).is_none()) {
        return Err(Error::Profile(format!(
            "it has no repository `{other}`, which --repo names"
        )));
    }
    let mut held = Vec::new();
    for given in &profile.repository {
        let commit = revisions.get(&given.name).unwrap_or(&given.commit);
        let mut one = Held::read(given, commit, profile, places)?;
        if let Some(folder) = overlays.get(&given.name) {
            one.put_over(folder, profile)?;
        }
        held.push(one);
    }
    let tree = Tree::read(profile, &held)?;
    let cases = tree.cases(profile)?;
    let pins = pins(profile, &held)?;
    let manifest = Manifest {
        schema: manifest::SCHEMA.to_owned(),
        engine: profile.engine.clone(),
        dated: profile.dated.clone(),
        profile: profile.sha256.clone(),
        parent,
        round: String::new(),
        counts: counts(profile),
        absent: profile.absent.clone(),
        pins,
        repositories: held.iter().map(Held::listed).collect(),
        tree: tree.sources(),
        cases,
    };
    let manifest = manifest.sealed().map_err(Error::Revision)?;
    // What `read` would refuse is not written.
    manifest.is_sound().map_err(|fault| {
        Error::Revision(format!(
            "its commits give no manifest that can be read: {fault}"
        ))
    })?;
    Ok(manifest)
}

/// What is counted, before it is.
fn counts(profile: &Profile) -> Vec<Count> {
    let of_tree = |name: &str, pinned| Count {
        name: name.to_owned(),
        group: None,
        suffix: None,
        pinned,
        found: 0,
    };
    let own = profile.count.iter().map(|one| Count {
        name: one.name.clone(),
        group: Some(one.group.clone()),
        suffix: Some(one.suffix.clone()),
        pinned: one.files,
        found: 0,
    });
    [
        of_tree(CASES, profile.cases),
        of_tree(HELPERS, profile.helpers),
    ]
    .into_iter()
    .chain(own)
    .collect()
}

/// Each pin with the hash of its file, which says the version and the name of each package
/// the pin settles. A later revision that no longer does is refused: its manifest would
/// repeat what its files do not say.
fn pins(profile: &Profile, held: &[Held<'_>]) -> Result<Vec<Pin>, Error> {
    let mut pins = Vec::new();
    for pin in &profile.pin {
        let of = held.iter().find(|one| one.given.name == pin.repository);
        let Some((of, file)) = of.and_then(|of| of.files.get(&pin.path).map(|file| (of, file)))
        else {
            return Err(Error::Profile(format!(
                "the pin `{}` has no file `{}` in `{}`",
                pin.name, pin.path, pin.repository
            )));
        };
        let text = String::from_utf8_lossy(&file.bytes);
        let packages = profile.package.iter().filter(|one| one.pin == pin.name);
        let said: Vec<&String> = pin
            .value
            .iter()
            .chain(packages.map(|one| &one.name))
            .collect();
        if let Some(unsaid) = said.iter().find(|one| !names(&text, one)) {
            return Err(Error::Profile(format!(
                "the pin `{}` says `{unsaid}`, and `{}` of `{}` at commit {} does not",
                pin.name, pin.path, pin.repository, of.commit
            )));
        }
        pins.push(Pin {
            name: pin.name.clone(),
            repository: pin.repository.clone(),
            path: pin.path.clone(),
            value: pin.value.clone(),
            sha256: digest::of(&file.bytes),
        });
    }
    Ok(pins)
}

/// Whether `text` has `word` whole, and not as a part of a longer name or version.
fn names(text: &str, word: &str) -> bool {
    let is_part = |one: char| one.is_alphanumeric() || matches!(one, '-' | '_' | '.');
    text.match_indices(word).any(|(at, found)| {
        let before = text.get(..at).and_then(|text| text.chars().next_back());
        let after = text
            .get(at + found.len()..)
            .and_then(|text| text.chars().next());
        !before.is_some_and(is_part) && !after.is_some_and(is_part)
    })
}

impl Manifest {
    /// Whether local files were put over any of its commits.
    #[must_use]
    pub fn has_local(&self) -> bool {
        self.repositories.iter().any(|one| !one.local.is_empty())
    }
}

impl Repository {
    /// How many files it has.
    #[must_use]
    pub fn files(&self) -> usize {
        let grouped: usize = self.groups.iter().map(|one| one.files.len()).sum();
        grouped + self.rest.files
    }
}

impl<'profile> Held<'profile> {
    /// What `given` says is to be read, at `commit`. At the pinned commit its tree must
    /// be the pinned one.
    fn read(
        given: &'profile profile::Repository,
        commit: &str,
        profile: &Profile,
        places: &Places,
    ) -> Result<Self, Error> {
        let repository = places.repository(&given.name, given.here)?;
        let commit = repository.commit(commit)?;
        let tree = repository.tree(&commit)?;
        if commit == given.commit && tree != given.tree {
            return Err(Error::Profile(format!(
                "it pins the tree {} for `{}`, and commit {commit} has {tree}",
                given.tree, given.name
            )));
        }
        let mut one = Self {
            given,
            commit,
            tree,
            files: BTreeMap::new(),
            links: Vec::new(),
            local: Vec::new(),
        };
        if given.listing == Listing::Identity && !profile.pins_in(&given.name) {
            return Ok(one);
        }
        let listed = repository.listed(&one.commit)?;
        let (links, files): (Vec<_>, Vec<_>) = listed.into_iter().partition(git::Listed::is_link);
        let files: Vec<_> = files
            .into_iter()
            .filter(|file| one.is_read(&file.path, profile))
            .collect();
        let objects: Vec<&str> = files.iter().map(|file| file.object.as_str()).collect();
        let blobs = repository.blobs(&objects)?;
        if given.listing == Listing::All {
            one.links = links
                .iter()
                .map(|link| format!("{} {}", link.path, link.object))
                .collect();
        }
        one.files = files
            .into_iter()
            .zip(blobs)
            .map(|(file, bytes)| {
                let mode = file.mode;
                (file.path, File { mode, bytes })
            })
            .collect();
        Ok(one)
    }

    /// Whether the file at `path` is read, as the profile lists the repository.
    fn is_read(&self, path: &str, profile: &Profile) -> bool {
        let name = &self.given.name;
        self.given.listing == Listing::All
            || profile
                .pin
                .iter()
                .any(|pin| pin.repository == *name && pin.path == path)
            || (self.given.listing == Listing::Layers
                && profile
                    .layer
                    .iter()
                    .any(|layer| layer.repository == *name && layer.name(path).is_some()))
    }

    /// Puts the files of `folder` over the commit's. One that is the commit's own, or
    /// that nothing reads, is refused: it would look like a change and be none.
    fn put_over(&mut self, folder: &Path, profile: &Profile) -> Result<(), Error> {
        let name = &self.given.name;
        let files = overlay::read(folder)?;
        for (path, local) in files {
            if !self.is_read(&path, profile) {
                return Err(Error::Revision(format!(
                    "nothing reads `{path}` of `{name}`, so a change of it would show nowhere"
                )));
            }
            let is_same = self
                .files
                .get(&path)
                .is_some_and(|file| file.bytes == local.bytes && file.mode == local.mode);
            if is_same {
                return Err(Error::Revision(format!(
                    "`{path}` of `{name}` is the commit's own, and no change"
                )));
            }
            let file = File {
                mode: local.mode.to_owned(),
                bytes: local.bytes,
            };
            self.files.insert(path.clone(), file);
            self.local.push(path);
        }
        Ok(())
    }

    /// How a manifest lists it.
    fn listed(&self) -> Repository {
        let mut groups: BTreeMap<&str, Vec<Entry>> = self
            .given
            .group
            .iter()
            .map(|group| (group.name.as_str(), Vec::new()))
            .collect();
        groups.insert(REST, Vec::new());
        if self.given.listing == Listing::All {
            for (path, file) in &self.files {
                groups
                    .entry(self.given.group(path))
                    .or_default()
                    .push(file.entry(path));
            }
        }
        let rest = groups.remove(REST).unwrap_or_default();
        Repository {
            name: self.given.name.clone(),
            commit: self.commit.clone(),
            tree: self.tree.clone(),
            listing: self.given.listing,
            groups: groups
                .into_iter()
                .map(|(name, files)| Group {
                    name: name.to_owned(),
                    digest: String::new(),
                    files,
                })
                .collect(),
            rest: Rest {
                files: rest.len(),
                digest: manifest::listed(&rest),
            },
            links: self.links.clone(),
            local: self.local.clone(),
        }
    }
}

impl File {
    /// How a manifest lists it, at `path`.
    fn entry(&self, path: &str) -> Entry {
        Entry {
            sha256: digest::of(&self.bytes),
            mode: self.mode.clone(),
            path: path.to_owned(),
        }
    }
}

impl Profile {
    /// Whether a pin's file is in the repository `name`.
    fn pins_in(&self, name: &str) -> bool {
        self.pin.iter().any(|pin| pin.repository == name)
    }
}

impl profile::Layer {
    /// The name the file at `path` has in the case tree, when it is one of this layer's.
    fn name<'path>(&self, path: &'path str) -> Option<&'path str> {
        path.strip_prefix(self.path.as_str())
            .filter(|name| name.ends_with(SCRIPT))
    }
}

/// The case tree, each file from the last layer that has it.
struct Tree<'held> {
    /// Its files, by their names in it.
    files: BTreeMap<&'held str, Leaf<'held>>,
}

/// A file of the case tree.
struct Leaf<'held> {
    /// The repository it is from.
    repository: &'held str,
    /// Its path there.
    path: &'held str,
    /// Its bytes.
    bytes: &'held [u8],
}

/// What a file of the case tree imports.
#[derive(Default)]
struct Reached {
    /// The files of the case tree.
    files: BTreeSet<String>,
    /// The packages that are settled.
    packages: BTreeSet<String>,
    /// The packages that are not.
    unresolved: BTreeSet<String>,
}

impl<'held> Tree<'held> {
    /// The case tree of `profile`. A local file that a later layer covers is refused.
    fn read(profile: &'held Profile, held: &'held [Held<'held>]) -> Result<Self, Error> {
        let mut files: BTreeMap<&str, Leaf<'_>> = BTreeMap::new();
        for layer in &profile.layer {
            let Some(of) = held.iter().find(|one| one.given.name == layer.repository) else {
                continue;
            };
            for (path, file) in &of.files {
                let Some(name) = layer.name(path) else {
                    continue;
                };
                let leaf = Leaf {
                    repository: &of.given.name,
                    path,
                    bytes: &file.bytes,
                };
                let Some(covered) = files.insert(name, leaf) else {
                    continue;
                };
                let is_local = held.iter().any(|one| {
                    one.given.name == covered.repository
                        && one.local.iter().any(|local| local == covered.path)
                });
                if is_local {
                    return Err(Error::Revision(format!(
                        "`{}` of `{}` is covered by the layer `{}` of `{}`, so a change of it \
                         would show nowhere",
                        covered.path, covered.repository, layer.path, layer.repository
                    )));
                }
            }
        }
        Ok(Self { files })
    }

    /// How a manifest lists it.
    fn sources(&self) -> Vec<Source> {
        self.files
            .iter()
            .map(|(name, leaf)| Source {
                name: (*name).to_owned(),
                repository: leaf.repository.to_owned(),
                path: leaf.path.to_owned(),
                sha256: digest::of(leaf.bytes),
            })
            .collect()
    }

    /// Each case, with everything it reaches.
    fn cases(&self, profile: &Profile) -> Result<Vec<Case>, Error> {
        let mut imported = BTreeMap::new();
        for (name, leaf) in &self.files {
            imported.insert(*name, self.imported(name, leaf, profile)?);
        }
        if let Some(gone) = profile
            .always
            .iter()
            .find(|one| !imported.contains_key(one.as_str()))
        {
            return Err(Error::Profile(format!(
                "every case stands on `{gone}`, which the case tree has not"
            )));
        }
        let names = self
            .files
            .keys()
            .filter(|name| name.ends_with(manifest::CASE));
        Ok(names.map(|name| case(name, &imported, profile)).collect())
    }

    /// What the file `name` imports by itself.
    fn imported(&self, name: &str, leaf: &Leaf<'_>, profile: &Profile) -> Result<Reached, Error> {
        let refused = |line, fault| Error::Import {
            file: name.to_owned(),
            line,
            fault,
        };
        let text = str::from_utf8(leaf.bytes)
            .map_err(|error| refused(1, format!("it is not UTF-8: {error}")))?;
        let imports = imports::read(text).map_err(|other| {
            let form = other.form;
            refused(
                other.line,
                format!("`{form}` is unsupported: what it brings in cannot be told"),
            )
        })?;
        let mut reached = Reached::default();
        for import in imports {
            let named = import.named;
            if named.starts_with('.') {
                let file = self.resolved(name, &named).ok_or_else(|| {
                    refused(
                        import.line,
                        format!("it imports `{named}`, which has no file"),
                    )
                })?;
                reached.files.insert(file);
            } else if named.starts_with(RUNTIME) || profile.settles(&named) {
                reached.packages.insert(named);
            } else {
                reached.unresolved.insert(named);
            }
        }
        Ok(reached)
    }

    /// The name of the file that `named` is to the file `from`.
    fn resolved(&self, from: &str, named: &str) -> Option<String> {
        let mut parts: Vec<&str> = from.split('/').collect();
        parts.pop();
        let steps = named.split('/');
        for part in steps {
            match part {
                "." | "" => {}
                ".." => {
                    parts.pop()?;
                }
                _ => parts.push(part),
            }
        }
        let base = parts.join("/");
        [
            base.clone(),
            format!("{base}{SCRIPT}"),
            format!("{base}/index{SCRIPT}"),
        ]
        .into_iter()
        .find(|file| self.files.contains_key(file.as_str()))
    }
}

impl Profile {
    /// Whether a pin settles the package `named`, or the package a path of it is in.
    fn settles(&self, named: &str) -> bool {
        self.package.iter().any(|one| {
            named
                .strip_prefix(one.name.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }
}

/// The case `name`, with what it reaches through every file `imported` tells of.
fn case(name: &str, imported: &BTreeMap<&str, Reached>, profile: &Profile) -> Case {
    let mut all = Reached::default();
    let mut left: Vec<&str> = vec![name];
    left.extend(profile.always.iter().map(String::as_str));
    while let Some(next) = left.pop() {
        if !all.files.insert(next.to_owned()) {
            continue;
        }
        let Some(own) = imported.get(next) else {
            continue;
        };
        left.extend(own.files.iter().map(String::as_str));
        all.packages.extend(own.packages.iter().cloned());
        all.unresolved.extend(own.unresolved.iter().cloned());
    }
    Case {
        name: name.to_owned(),
        digest: String::new(),
        files: all.files.into_iter().collect(),
        packages: all.packages.into_iter().collect(),
        unresolved: all.unresolved.into_iter().collect(),
    }
}
