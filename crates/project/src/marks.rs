//! How a folder is known for a project, and for whose. Reading, recording and taking a
//! changed lock all ask here, of every release they were given.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

use crate::document;
use crate::project::FILE;
use crate::project::FOLDER;
use crate::provider::Known;
use crate::refusal::Refusal;
use crate::refusal::Word;
use crate::safe;
use crate::write;

/// The most bytes a file with a mark has.
const MOST: u64 = 16 * 1024 * 1024;

/// The longest text a mark asks for.
const LONGEST: usize = 512;

/// The marks that are looked for whichever releases were given.
const CATALOG: &str = include_str!("../catalog.json");

/// The schema of the catalog.
const SCHEMA: &str = "ignibyte.marks/1";

/// The marks a reader knows with no release at hand.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    #[serde(rename = "schema")]
    _schema: String,
    #[serde(deserialize_with = "document::objects")]
    engines: Vec<Listed>,
}

/// One engine of the catalog.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listed {
    engine: String,
    #[serde(deserialize_with = "document::sets")]
    marks: Vec<Vec<Mark>>,
}

/// Every engine that is looked for, and its sets of marks: the catalog's, and those of each
/// release that was given.
#[derive(Debug)]
pub(crate) struct Engines(BTreeMap<String, Vec<Vec<Mark>>>);

impl Engines {
    /// The catalog's engines and those of `known`.
    ///
    /// # Errors
    ///
    /// `malformed`, when this program was built with a catalog that is none.
    pub(crate) fn of(known: &[&Known]) -> Result<Self, Refusal> {
        let catalog: Catalog = document::read(CATALOG.as_bytes(), SCHEMA, "catalog.json")?;
        let listed = catalog.engines.into_iter();
        let mut engines: BTreeMap<String, Vec<Vec<Mark>>> =
            listed.map(|one| (one.engine, one.marks)).collect();
        for one in known {
            engines
                .entry(one.provider.engine.clone())
                .or_default()
                .extend(one.provider.marks.iter().cloned());
        }
        Ok(Self(engines))
    }

    /// Their names, in order.
    pub(crate) fn names(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}

/// One file by which an engine's projects are known: with its first line, or the `schema` of
/// its JSON object, and not both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    /// The file, by its path in the project.
    pub path: String,
    /// Its first line, without the line end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_line: Option<String>,
    /// The value of its `schema`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
}

/// Whether a folder has a mark.
enum Held {
    Yes,
    No,
    /// Something is there that is not read: a link, a pipe, a file too large.
    Unsafe(Refusal),
}

impl Mark {
    /// What of its values cannot be.
    pub(crate) fn fault(&self) -> Option<String> {
        let is_text = |text: &String| {
            !text.is_empty() && text.len() <= LONGEST && !text.contains(char::is_control)
        };
        let is_one = match (&self.first_line, &self.schema) {
            (Some(text), None) | (None, Some(text)) => is_text(text),
            _ => false,
        };
        (!is_one || !safe::is_below(&self.path)).then(|| {
            format!(
                "the mark `{}` needs a path inside a project, and a `first_line` or a `schema`",
                self.path.escape_debug()
            )
        })
    }

    /// Whether the folder `root` has it.
    fn held(&self, root: &Path) -> Result<Held, Refusal> {
        let bytes = match safe::within(root, &self.path, MOST) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(Held::No),
            Err(refusal) if refusal.word() == Word::UnsafePath => {
                return Ok(Held::Unsafe(refusal));
            }
            Err(refusal) => return Err(refusal),
        };
        let is_held = if let Some(line) = &self.first_line {
            bytes.split(|byte| *byte == b'\n').next() == Some(line.as_bytes())
        } else {
            serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|its| its.get("schema")?.as_str().map(str::to_owned))
                == self.schema
        };
        Ok(if is_held { Held::Yes } else { Held::No })
    }
}

/// What a folder shows of being a project.
#[derive(Debug, Default)]
pub(crate) struct Look {
    /// The engines one whole set of whose marks is there.
    pub(crate) whole: BTreeSet<String>,
    /// The engines of whose marks a part is there.
    pub(crate) part: BTreeSet<String>,
    /// Whether something has the name of a project's file.
    pub(crate) is_recorded: bool,
    /// The engines that keep a mark in the metadata folder, so that more there may be theirs.
    homes: BTreeSet<String>,
    /// An entry of the metadata folder that is not of this contract, the first by name.
    more: Option<String>,
    /// Why a mark could not be read.
    mark: Option<Refusal>,
    /// Why the metadata folder could not be.
    folder: Option<Refusal>,
}

impl Look {
    /// Looks at the folder `root`, for each of `engines`.
    ///
    /// # Errors
    ///
    /// `unreadable`.
    pub(crate) fn at(root: &Path, engines: &Engines) -> Result<Self, Refusal> {
        let mut look = Self::default();
        look.metadata(&root.join(FOLDER))?;
        for (engine, sets) in &engines.0 {
            for set in sets {
                look.set(root, engine, set)?;
            }
        }
        for engine in &look.whole {
            look.part.remove(engine);
        }
        Ok(look)
    }

    /// Looks for the marks `set` of `engine`.
    fn set(&mut self, root: &Path, engine: &str, set: &[Mark]) -> Result<(), Refusal> {
        let is_home = |mark: &Mark| Path::new(&mark.path).starts_with(FOLDER);
        if set.iter().any(is_home) {
            self.homes.insert(engine.to_owned());
        }
        let mut held = 0;
        for mark in set {
            match mark.held(root)? {
                Held::Yes => held += 1,
                Held::No => {}
                Held::Unsafe(refusal) => self.mark = Some(refusal),
            }
        }
        if held == set.len() {
            self.whole.insert(engine.to_owned());
        } else if held > 0 {
            self.part.insert(engine.to_owned());
        }
        Ok(())
    }

    /// Looks at the metadata folder `path`.
    fn metadata(&mut self, path: &Path) -> Result<(), Refusal> {
        match fs::symlink_metadata(path) {
            Ok(its) if its.is_dir() => {}
            Ok(_) => {
                self.folder = Some(Refusal::new(
                    Word::UnsafePath,
                    format!("{} is not a folder of its own", path.display()),
                ));
                return Ok(());
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                return Ok(());
            }
            Err(error) => return Err(Refusal::io("look at", path)(error)),
        }
        for entry in fs::read_dir(path).map_err(Refusal::io("read", path))? {
            let name = entry.map_err(Refusal::io("read", path))?.file_name();
            if name == FILE {
                self.is_recorded = true;
            } else if !write::is_residue(&path.join(&name)) {
                let name = name.to_string_lossy().into_owned();
                if self.more.as_ref().is_none_or(|first| name < *first) {
                    self.more = Some(name);
                }
            }
        }
        Ok(())
    }

    /// Whether the folder is a project's root, sound or not. What cannot be read as a mark
    /// makes none of a folder that shows nothing else.
    pub(crate) fn is_root(&self) -> bool {
        self.is_recorded
            || self.more.is_some()
            || self.folder.is_some()
            || !self.whole.is_empty()
            || !self.part.is_empty()
    }

    /// Refuses what may not be read.
    pub(crate) fn safe(&mut self) -> Result<(), Refusal> {
        self.folder
            .take()
            .or_else(|| self.mark.take())
            .map_or(Ok(()), Err)
    }

    /// Refuses a project of `engine` with another engine's mark, or with metadata that is not
    /// that engine's.
    ///
    /// # Errors
    ///
    /// `ambiguous`.
    pub(crate) fn only(&self, engine: &str, root: &Path) -> Result<(), Refusal> {
        let has_other = self.whole.iter().chain(&self.part).any(|one| one != engine);
        if has_other || self.unexplained(Some(engine)).is_some() {
            Err(self.ambiguous(Some(engine), root))
        } else {
            Ok(())
        }
    }

    /// The entry of the metadata folder that is not `engine`'s.
    fn unexplained(&self, engine: Option<&str>) -> Option<&str> {
        self.more
            .as_deref()
            .filter(|_| !engine.is_some_and(|engine| self.homes.contains(engine)))
    }

    /// The engine of a project with no file. `None` when nothing here is of any.
    ///
    /// # Errors
    ///
    /// `ambiguous`, unless it is one engine's whole set of marks and nothing else.
    pub(crate) fn engine(&self, root: &Path) -> Result<Option<&str>, Refusal> {
        let engine = self.whole.first().map(String::as_str);
        if self.whole.len() > 1 || !self.part.is_empty() || self.unexplained(engine).is_some() {
            Err(self.ambiguous(engine, root))
        } else {
            Ok(engine)
        }
    }

    /// The refusal of a folder that is not one engine's alone.
    fn ambiguous(&self, engine: Option<&str>, root: &Path) -> Refusal {
        let mut seen: Vec<String> = Vec::new();
        seen.extend(self.whole.iter().map(|one| format!("the marks of `{one}`")));
        seen.extend(
            self.part
                .iter()
                .map(|one| format!("a part of the marks of `{one}`")),
        );
        if let Some(name) = self.unexplained(engine) {
            seen.push(format!(
                "`{FOLDER}/{}`, which no mark explains",
                name.escape_debug()
            ));
        }
        Refusal::new(
            Word::Ambiguous,
            format!(
                "{} has {}; find out what made it, and move what is another's away yourself",
                root.display(),
                seen.join(" and ")
            ),
        )
    }
}
