//! A thing of the app, as its files tell it: a passage, or that there is none, or
//! that it is not known. The files are read as they are, never as the surface or a
//! search had them.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::catalog;
use crate::engine;
use crate::entity;
use crate::entity::Spec;
use crate::error::Error;
use crate::explain::page;
use crate::explain::page::Section;
use crate::knowledge::address::Address;
use crate::knowledge::address::KINDS;
use crate::knowledge::address::Kind;
use crate::knowledge::address::PAGE;
use crate::knowledge::toml_lines;
use crate::product;
use crate::product::Capability;
use crate::product::Rule;
use crate::rules;
use crate::workflow::git;

/// The folder of the pages an agent writes.
const DOCS: &str = "docs";

/// The one of them that is generated, and explains nothing.
const WIKI: &str = "docs/wiki.md";

/// The folder of the modules, each with the folders of an app.
const MODULES: &str = "modules";

/// The endings of the files a passage is of.
const TEXTS: [&str; 5] = [".toml", ".md", ".rs", ".html", ".ts"];

/// A piece of the app's own text, by its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Passage {
    /// Its address.
    pub(crate) address: Address,
    /// Where it stands: `entities/locker.entity.toml:11-11`.
    pub(crate) place: String,
    /// The files it is of.
    pub(crate) files: Vec<String>,
    /// The text.
    pub(crate) text: String,
}

impl Passage {
    /// The digest of the text.
    pub(crate) fn hash(&self) -> String {
        rustal_wf::digest(&self.text)
    }
}

/// What the app has at an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// The passage.
    Here(Passage),
    /// Nothing, though every file that could have told of it was read. These are
    /// the names there are.
    Absent(Vec<String>),
}

impl Found {
    /// The digest of what was found at `address`: one for all that is absent.
    pub(crate) fn hash(&self, address: &Address) -> String {
        match self {
            Self::Here(passage) => passage.hash(),
            Self::Absent(_) => absence(address),
        }
    }
}

/// The digest that stands for `address` where the app has no such thing.
pub(crate) fn absence(address: &Address) -> String {
    rustal_wf::digest(&format!("absent {address}"))
}

/// The app's files in a folder: on disk, or as a commit has them.
#[derive(Clone, Debug)]
pub(crate) struct Tree {
    /// The folder.
    folder: PathBuf,
}

impl Tree {
    /// The files in `folder`.
    pub(crate) fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_owned(),
        }
    }

    /// The files the commit `commit` of the app at `root` holds, written once
    /// among what `ignibyte` keeps for itself.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when git fails, and [`Error::Io`] when a file cannot be
    /// written.
    pub(crate) fn of(root: &Path, commit: &str) -> Result<Self, Error> {
        let folder = git::scratch(root)?.join(format!("sources-{commit}"));
        if !folder.is_dir() {
            // Another call may write it now, so it is put in its place whole.
            let beside = folder.with_extension(format!("{}.new", std::process::id()));
            let is_text = |path: &str| TEXTS.iter().any(|ending| path.ends_with(ending));
            git::sources(root, commit, is_text, &beside)?;
            if let Err(error) = fs::rename(&beside, &folder) {
                let _ = fs::remove_dir_all(&beside);
                if !folder.is_dir() {
                    return Err(Error::io(format!("write {}", folder.display()))(error));
                }
            }
        }
        Ok(Self { folder })
    }

    /// The folder.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// The text of the file `path`; empty when it is not there.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be read.
    pub(crate) fn text(&self, path: &str) -> Result<String, Error> {
        Ok(engine::read(&self.folder.join(path))?.unwrap_or_default())
    }

    /// What the app has at `address`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when that is not known, since a file that could tell of
    /// it cannot be read.
    pub(crate) fn find(&self, address: &Address) -> Result<Found, Error> {
        let unknown = |error: Error| {
            Error::Refused(format!(
                "it is not known whether the app has `{address}`: {error}"
            ))
        };
        match address {
            Address::Entity(name) => self.entity(address, name).map_err(unknown),
            Address::Field(name, field) => self.field(address, name, field).map_err(unknown),
            Address::Guard(name, nth) => self.guard(address, name, *nth).map_err(unknown),
            Address::Capability(name) => self.capability(address, name, None).map_err(unknown),
            Address::Scenario(name, id) => {
                self.capability(address, name, Some(id)).map_err(unknown)
            }
            Address::Rule(name) => self.rule(address, name).map_err(unknown),
            Address::Section(..) => self.section(address).map_err(unknown),
            Address::Recipe(command) => recipe(address, command),
            Address::Thing(kind, name) => self.thing(address, kind, name).map_err(unknown),
            Address::Inventory | Address::Page(_) => Ok(Found::Absent(Vec::new())),
        }
    }

    /// The passage `address` of the lines `ranges` of the file `path`; the whole of
    /// it when there are none.
    fn lines(
        &self,
        address: &Address,
        path: &str,
        ranges: &[(usize, usize)],
    ) -> Result<Found, Error> {
        let text = self.text(path)?;
        let whole = [(1, text.lines().count())];
        let ranges = if ranges.is_empty() { &whole } else { ranges };
        let from = ranges.iter().map(|(from, _)| *from).min().unwrap_or(1);
        let to = ranges.iter().map(|(_, to)| *to).max().unwrap_or(1);
        Ok(Found::Here(Passage {
            address: address.clone(),
            place: format!("{path}:{from}-{to}"),
            files: vec![path.to_owned()],
            text: toml_lines::cut(&text, ranges),
        }))
    }

    /// The app's entities, each with its file.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when a spec is refused.
    pub(crate) fn entities(&self) -> Result<Vec<(String, Spec)>, Error> {
        entity::specs(&self.folder)
    }

    /// The names of the entities, for one that is not there.
    fn no_entity(&self) -> Result<Found, Error> {
        let mut names: Vec<String> = self
            .entities()?
            .into_iter()
            .map(|(_, one)| one.name)
            .collect();
        names.sort();
        Ok(Found::Absent(names))
    }

    /// The head of the entity `name`.
    fn entity(&self, address: &Address, name: &str) -> Result<Found, Error> {
        const KEYS: [&str; 5] = ["name", "table", "about", "owner", "single"];
        const TABLES: [&str; 2] = ["access", "public"];
        let entities = self.entities()?;
        let Some((path, _)) = entities.iter().find(|(_, one)| one.name == name) else {
            return self.no_entity();
        };
        let mut ranges = Vec::new();
        for table in toml_lines::tables(&self.text(path)?) {
            if table.name.is_empty() {
                let keys = table.keys.iter();
                let own = keys.filter(|(key, _)| KEYS.contains(&key.as_str()));
                ranges.extend(own.map(|(_, lines)| *lines));
            } else if TABLES.contains(&table.name.as_str()) {
                ranges.push(table.lines);
            }
        }
        self.lines(address, path, &ranges)
    }

    /// The field `field` of the entity `name`.
    fn field(&self, address: &Address, name: &str, field: &str) -> Result<Found, Error> {
        let entities = self.entities()?;
        let Some((path, spec)) = entities.iter().find(|(_, one)| one.name == name) else {
            return self.no_entity();
        };
        if spec.field(field).is_none() {
            let names = spec.fields.iter().map(|(name, _)| name.clone());
            return Ok(Found::Absent(names.collect()));
        }
        let tables = toml_lines::tables(&self.text(path)?);
        let own = format!("fields.{field}");
        let mut ranges = Vec::new();
        for table in &tables {
            if table.name == own || table.name.starts_with(&format!("{own}.")) {
                ranges.push(table.lines);
            } else if table.name == "fields" {
                let keys = table.keys.iter();
                let of =
                    keys.filter(|(key, _)| key == field || key.split('.').next() == Some(field));
                ranges.extend(of.map(|(_, lines)| *lines));
            }
        }
        // A field written in another way is not lost: its file is the passage.
        self.lines(address, path, &ranges)
    }

    /// The `nth` guard of the entity `name`.
    fn guard(&self, address: &Address, name: &str, nth: usize) -> Result<Found, Error> {
        let entities = self.entities()?;
        let Some((path, _)) = entities.iter().find(|(_, one)| one.name == name) else {
            return self.no_entity();
        };
        let tables = toml_lines::tables(&self.text(path)?);
        let guards: Vec<_> = tables
            .iter()
            .filter(|table| table.name == "guard")
            .collect();
        let Some(table) = guards.get(nth.saturating_sub(1)) else {
            let names = (1..=guards.len()).map(|nth| format!("guard:{nth}"));
            return Ok(Found::Absent(names.collect()));
        };
        self.lines(address, path, &[table.lines])
    }

    /// The app's capabilities, each with its file.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when one is refused.
    pub(crate) fn capabilities(&self) -> Result<Vec<(String, Capability)>, Error> {
        product::capabilities(&self.folder)
    }

    /// The app's rules, each with its file.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when one is refused.
    pub(crate) fn rules(&self) -> Result<Vec<(String, Rule)>, Error> {
        product::rules(&self.folder)
    }

    /// The head of the capability `name`, or its scenario `id`.
    fn capability(&self, address: &Address, name: &str, id: Option<&str>) -> Result<Found, Error> {
        let all = self.capabilities()?;
        let Some((path, capability)) = all.iter().find(|(_, one)| one.name == name) else {
            let names = all.into_iter().map(|(_, one)| one.name);
            return Ok(Found::Absent(names.collect()));
        };
        let tables = toml_lines::tables(&self.text(path)?);
        let Some(id) = id else {
            let head: Vec<(usize, usize)> = tables.iter().take(1).map(|one| one.lines).collect();
            return self.lines(address, path, &head);
        };
        let mut scenarios = capability.scenarios.iter();
        let Some(at) = scenarios.position(|one| one.id == id) else {
            let names = capability.scenarios.iter().map(|one| one.id.clone());
            return Ok(Found::Absent(names.collect()));
        };
        let mut own = tables.iter().filter(|table| table.name == "scenario");
        let lines: Vec<(usize, usize)> = own.nth(at).map(|one| one.lines).into_iter().collect();
        self.lines(address, path, &lines)
    }

    /// The rule `name`.
    fn rule(&self, address: &Address, name: &str) -> Result<Found, Error> {
        let all = self.rules()?;
        match all.iter().find(|(_, one)| one.name == name) {
            Some((path, _)) => self.lines(address, path, &[]),
            None => Ok(Found::Absent(
                all.into_iter().map(|(_, one)| one.name).collect(),
            )),
        }
    }

    /// The marked sections of the app's pages.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when a page cannot be read.
    pub(crate) fn sections(&self) -> Result<Vec<Section>, Error> {
        let mut out = Vec::new();
        let paths = engine::within(&self.folder.join(DOCS))?;
        for path in paths {
            let path = format!("{DOCS}/{path}");
            let is_page = Path::new(&path).extension().is_some_and(|end| end == "md");
            if is_page && path != WIKI {
                out.extend(page::read(&path, &self.text(&path)?).sections);
            }
        }
        Ok(out)
    }

    /// The marked section `address` names.
    fn section(&self, address: &Address) -> Result<Found, Error> {
        let sections = self.sections()?;
        let own = |one: &&Section| match address {
            Address::Section(page, title) => one.is(page, title),
            _ => false,
        };
        let Some(section) = sections.iter().find(own) else {
            let names = sections.iter().map(Section::place);
            return Ok(Found::Absent(names.collect()));
        };
        let text = self.text(&section.page)?;
        let lines = (section.line, page::last_line(&text, section.line));
        self.lines(address, &section.page, &[lines])
    }

    /// The files the section `address` explains that are not as they were when it
    /// did; none for what is no section. `root` is the app, whose git is asked.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when a page cannot be read.
    pub(crate) fn behind(&self, root: &Path, address: &Address) -> Result<Vec<String>, Error> {
        let Address::Section(page, title) = address else {
            return Ok(Vec::new());
        };
        let sections = self.sections()?;
        let Some(section) = sections.iter().find(|one| one.is(page, title)) else {
            return Ok(Vec::new());
        };
        let behind = section.sources.iter().filter(|source| {
            // A file that is gone is not as it was explained either.
            let now = git::hash(root, &self.folder.join(&source.path)).ok();
            now.is_none() || source.hash != now
        });
        Ok(behind.map(|source| source.path.clone()).collect())
    }

    /// The things of the kind `kind` there are, each its name and its spec's file.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] naming a spec that does not read, or says no name.
    pub(crate) fn things(&self, kind: &Kind) -> Result<Vec<(String, String)>, Error> {
        let mut out = Vec::new();
        for top in self.tops()? {
            let folder = format!("{top}{}", kind.folder);
            let files = engine::within(&self.folder.join(&folder))?;
            for file in files {
                let Some(stem) = file.strip_suffix(kind.suffix) else {
                    continue;
                };
                let path = format!("{folder}/{file}");
                let spec: toml::Table = toml::from_str(&self.text(&path)?)
                    .map_err(|error| Error::Specs(vec![format!("{path}: {}", error.message())]))?;
                if kind.name == PAGE {
                    let stem = stem.strip_prefix("shell/").unwrap_or(stem);
                    out.push((stem.replace('_', "-"), path));
                    continue;
                }
                // One that says no name may be the very thing that is asked for.
                let name = spec.get("name").and_then(toml::Value::as_str);
                let Some(name) = name.filter(|name| !name.is_empty()) else {
                    return Err(Error::Specs(vec![format!("{path}: it says no `name`")]));
                };
                out.push((name.to_owned(), path.clone()));
                // A command is told by what is typed as well.
                let typed = spec.get("command").and_then(toml::Value::as_str);
                out.extend(typed.map(|typed| (typed.to_owned(), path)));
            }
        }
        out.sort();
        Ok(out)
    }

    /// What stands before each folder of specs: nothing, and each module's own.
    fn tops(&self) -> Result<Vec<String>, Error> {
        let mut out = vec![String::new()];
        let folder = self.folder.join(MODULES);
        if !folder.is_dir() {
            return Ok(out);
        }
        let fault = || Error::io(format!("list {MODULES}"));
        let entries = fs::read_dir(&folder).map_err(fault())?;
        for entry in entries {
            let name = entry.map_err(fault())?.file_name();
            out.push(format!("{MODULES}/{}/", name.to_string_lossy()));
        }
        out.sort();
        Ok(out)
    }

    /// The thing `name` of `kind`: its spec, and what is written into its seams.
    fn thing(&self, address: &Address, kind: &str, name: &str) -> Result<Found, Error> {
        let Some(kind) = Kind::of(kind) else {
            return Ok(Found::Absent(Vec::new()));
        };
        let all = self.things(kind)?;
        let Some((_, path)) = all.iter().find(|(one, _)| one == name) else {
            return Ok(Found::Absent(
                all.into_iter().map(|(name, _)| name).collect(),
            ));
        };
        let mut files = vec![path.clone()];
        for seam in seams(kind, path) {
            if self.folder.join(&seam).is_file() {
                files.push(seam);
            }
        }
        let mut text = String::new();
        let mut places = Vec::new();
        for file in &files {
            let own = self.text(file)?;
            places.push(format!("{file}:1-{}", own.lines().count()));
            if files.len() > 1 {
                text.push_str(&format!("-- {file}\n"));
            }
            text.push_str(&own);
        }
        Ok(Found::Here(Passage {
            address: address.clone(),
            place: places.join(", "),
            files,
            text,
        }))
    }

    /// The thing the app's file `path` belongs to; none when no spec says.
    ///
    /// # Errors
    ///
    /// What the specs return.
    pub(crate) fn owner(&self, path: &str) -> Result<Option<Address>, Error> {
        for (file, entity) in self.entities()? {
            if file == path {
                return Ok(Some(Address::Entity(entity.name)));
            }
        }
        for kind in &KINDS {
            for (name, file) in self.things(kind)? {
                if file == path || seams(kind, &file).iter().any(|seam| seam == path) {
                    return Ok(Some(Address::Thing(kind.name, name)));
                }
            }
        }
        Ok(None)
    }
}

/// The seams of the thing of `kind` whose spec is `path`. The one handler of a
/// crud is its list's.
fn seams(kind: &Kind, path: &str) -> Vec<String> {
    let (top, own) = match path.split_once(&format!("{}/", kind.folder)) {
        Some((top, own)) => (top, own),
        None => ("", path),
    };
    let stem = own.strip_suffix(kind.suffix).unwrap_or(own);
    let stem = match (kind.name, stem.rsplit_once('/')) {
        (PAGE, Some(("shell", stem) | (stem, "index"))) => stem,
        (PAGE, Some(_)) => return Vec::new(),
        _ => stem,
    };
    kind.seams
        .iter()
        .map(|seam| {
            let seam = seam
                .replace("{-}", &stem.replace('_', "-"))
                .replace("{}", stem);
            format!("{top}{seam}")
        })
        .collect()
}

/// The recipe whose command is `command`, as the catalog in this program has it.
fn recipe(address: &Address, command: &str) -> Result<Found, Error> {
    let whole = format!("ignibyte {command}");
    let recipes = catalog::recipes()?;
    let own = |command: &str| command.split(' ').take(2).collect::<Vec<&str>>().join(" ");
    let Some(recipe) = recipes.iter().find(|one| own(&one.command) == whole) else {
        let names = recipes.iter().map(|one| own(&one.command));
        return Ok(Found::Absent(names.collect()));
    };
    let mut text = format!("{}\n{}.\n", recipe.command, recipe.capability);
    for argument in &recipe.arguments {
        let name = match argument.form {
            catalog::Form::Positional => format!("<{}>", argument.id),
            _ => format!("--{}", argument.id),
        };
        text.push_str(&format!("{name}: {}\n", argument.help));
    }
    for seam in &recipe.seams {
        let of = |key: &str| seam.get(key).and_then(toml::Value::as_str).unwrap_or("");
        text.push_str(&format!("seam {}: {}\n", of("place"), of("edit")));
    }
    Ok(Found::Here(Passage {
        address: address.clone(),
        place: "in this `ignibyte`".to_owned(),
        files: Vec::new(),
        text,
    }))
}

/// The recipe that makes a thing of `address`'s kind.
pub(crate) fn maker(address: &Address) -> String {
    let kind = match address {
        Address::Entity(_) | Address::Field(..) | Address::Guard(..) => "entity",
        Address::Capability(_) | Address::Scenario(..) => "capability",
        Address::Rule(_) => "rule",
        Address::Thing(kind, _) => kind,
        Address::Inventory | Address::Section(..) | Address::Page(_) | Address::Recipe(_) => {
            return String::new();
        }
    };
    format!("`ignibyte make:{kind}` makes one.")
}

/// Whether `word` is among the words of `text`, in one or in many.
pub(crate) fn shares(text: &str, word: &str) -> bool {
    let word = word.to_lowercase();
    let many = rules::plural(&word);
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|one| !one.is_empty())
        .any(|one| one == word || one == many || rules::plural(one) == word)
}
