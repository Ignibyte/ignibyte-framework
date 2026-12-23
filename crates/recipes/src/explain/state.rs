//! The app as it is on disk, with what its pages are held to: the commit the
//! open run began from, and what its record tells since.

use std::collections::BTreeMap;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::path::Path;

use rustal_wf::Log;

use crate::engine;
use crate::error::Error;
use crate::explain::cover;
use crate::explain::cover::Recipes;
use crate::explain::hold;
use crate::explain::judge;
use crate::explain::judge::Case;
use crate::explain::judge::Owed;
use crate::explain::judge::Sight;
use crate::explain::judge::Told;
use crate::explain::page;
use crate::explain::verdict::Depth;
use crate::wiki;
use crate::workflow::git;
use crate::workflow::git::Listing;
use crate::workflow::store;

/// The folder of the pages.
const PAGES: &str = "docs/";

/// The file, in [`git::scratch`], that one process at a time holds while it reads
/// the pages and keeps what they say.
const LOCK: &str = "wiki.lock";

/// The file, in [`git::scratch`], of what the recipes were asked for a hook. A
/// pass never reads it.
const ASKED: &str = "wiki-asked.json";

/// An app as it is on disk, with what it is held to.
#[derive(Debug)]
pub(super) struct State {
    /// What it began from: the open run's base, or the last commit.
    pub(super) base: Sight,
    /// What it is.
    pub(super) now: Sight,
    /// The open run's record; empty when none is open.
    log: Log,
    /// Whether a file that changed must be explained: while a run is open, and
    /// once an app's pages are held.
    pub(super) asks: bool,
}

impl State {
    /// Reads the app at `root`, and keeps what its pages say for the first
    /// time. One process does so at a time, so that what it kept is of the
    /// files it saw.
    ///
    /// # Errors
    ///
    /// What git and the records return.
    pub(super) fn new(root: &Path) -> Result<Self, Error> {
        let _held = lock(root)?;
        let (run, log) = store::open(root)?.unzip();
        let from = match &run {
            Some(run) => Some(run.base().to_owned()),
            None => git::commit(root)?,
        };
        let base = match &from {
            Some(from) => sight(root, &git::listing_of(root, from)?)?,
            None => Sight::default(),
        };
        let asks = run.is_some()
            || base.sections().next().is_some()
            || (from.is_some() && store::texts(root)?.iter().any(|text| hold::adopts(text)));
        let mut state = Self {
            now: sight(root, &git::listing(root)?)?,
            base,
            log: log.unwrap_or_default(),
            asks,
        };
        let unseen = state.case(&state.moments()).unseen();
        if let (Some(run), Some(event)) = (run, unseen) {
            store::add(root, run.name(), &mut state.log, event)?;
        }
        Ok(state)
    }

    /// The moments the run's record tells.
    pub(super) fn moments(&self) -> Vec<Told<'_>> {
        judge::moments(self.log.events())
    }

    /// The case the app is, with `moments`, its own.
    pub(super) fn case<'case>(&'case self, moments: &'case [Told<'case>]) -> Case<'case> {
        Case {
            base: &self.base,
            moments,
            now: &self.now,
        }
    }

    /// The fault of each section that names a file whose whole a recipe writes.
    ///
    /// # Errors
    ///
    /// What git and the specs return.
    pub(super) fn generated(&self, root: &Path) -> Result<Vec<Owed>, Error> {
        let mut named = Vec::new();
        for section in self.now.sections() {
            for source in &section.sources {
                if let Some(hash) = self.now.files.get(&source.path) {
                    named.push((section, source, hash.as_str()));
                }
            }
        }
        let hashes: Vec<&str> = named.iter().map(|(_, _, hash)| *hash).collect();
        let texts = git::texts(root, &hashes)?;
        // Each file a recipe writes into these folders says so at its top. The
        // plan is what proves it; one that does not say so needs no plan.
        let headed: Vec<_> = named
            .iter()
            .zip(&texts)
            .filter(|(_, text)| text.lines().take(2).any(|line| line.contains("@generated")))
            .collect();
        if headed.is_empty() {
            return Ok(Vec::new());
        }
        let recipes = Recipes::new(root)?;
        Ok(headed
            .into_iter()
            .filter_map(|((section, source, _), text)| {
                let recipe = recipes.writes(&source.path, text)?;
                let fault = format!(
                    "{} is what the recipe `{recipe}` writes; name the spec it is written from",
                    source.path
                );
                Some(Owed::fault(&section.page, source.line, fault))
            })
            .collect())
    }

    /// Whether `path`, a file that is there, says a recipe wrote it.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when git fails.
    fn is_labeled(&self, root: &Path, path: &str) -> Result<bool, Error> {
        let Some(hash) = self.now.files.get(path) else {
            return Ok(false);
        };
        Ok(git::texts(root, &[hash])?
            .iter()
            .any(|text| text.contains("@generated")))
    }

    /// The files that changed since the base and that are not the recipes'.
    /// At [`Depth::Quick`], those a section names are left out.
    ///
    /// # Errors
    ///
    /// What git and the specs return.
    pub(super) fn written(&self, root: &Path, depth: Depth) -> Result<Vec<String>, Error> {
        let file = git::scratch(root)?.join(ASKED);
        let mut known: BTreeMap<String, bool> = match depth {
            // What does not read is asked again.
            Depth::Quick => engine::read(&file)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            Depth::Whole => BTreeMap::new(),
        };
        let key = |path: &str| {
            let hash = |sight: &Sight| sight.files.get(path).cloned().unwrap_or_default();
            format!("{path} {} {}", hash(&self.base), hash(&self.now))
        };
        let mut changed = self.now.changed(&self.base);
        if depth == Depth::Quick {
            changed.retain(|path| !self.now.explains(path));
        }
        let new: Vec<&String> = changed
            .iter()
            .filter(|path| !known.contains_key(&key(path)))
            .collect();
        if !new.is_empty() {
            let recipes = match Recipes::new(root) {
                Ok(recipes) => recipes,
                // A spec half written is told by its own check. A new file that
                // claims no recipe is asked for all the same, and what may be a
                // recipe's waits for the next call.
                Err(Error::Specs(_)) if depth == Depth::Quick => {
                    let mut sure = Vec::new();
                    for path in changed {
                        let is_new = !self.base.files.contains_key(&path);
                        let is_sure = known.get(&key(&path)) == Some(&false)
                            || (is_new && !self.is_labeled(root, &path)?);
                        if is_sure {
                            sure.push(path);
                        }
                    }
                    return Ok(sure);
                }
                Err(error) => return Err(error),
            };
            for path in new {
                let text = |sight: &Sight| -> Result<Option<String>, Error> {
                    let Some(hash) = sight.files.get(path) else {
                        return Ok(None);
                    };
                    Ok(git::texts(root, &[hash])?.pop())
                };
                let (was, now) = (text(&self.base)?, text(&self.now)?);
                let made = recipes.made(path, was.as_deref(), &now.unwrap_or_default());
                known.insert(key(path), made);
            }
            if depth == Depth::Quick {
                let text = serde_json::to_string(&known)
                    .map_err(|error| Error::Recipe(format!("what the recipes said: {error}")))?;
                fs::write(&file, text).map_err(Error::io(format!("write {}", file.display())))?;
            }
        }
        changed.retain(|path| known.get(&key(path)) != Some(&true));
        Ok(changed)
    }
}

/// Keeps what the pages say for the first time in the record of the open run,
/// so that it is never taken for words on files that change later.
///
/// # Errors
///
/// What git and the records return.
pub(crate) fn observe(root: &Path) -> Result<(), Error> {
    State::new(root).map(|_| ())
}

/// The lock [`LOCK`], held until it is dropped.
fn lock(root: &Path) -> Result<File, Error> {
    let path = git::scratch(root)?.join(LOCK);
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(Error::io(format!("open {}", path.display())))?;
    file.lock()
        .map_err(Error::io(format!("lock {}", path.display())))?;
    Ok(file)
}

/// The app as `listing` has it.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(super) fn sight(root: &Path, listing: &Listing) -> Result<Sight, Error> {
    let is_page = |path: &str| {
        path.starts_with(PAGES)
            && path != wiki::FILE
            && path
                .rsplit_once('.')
                .is_some_and(|(_, end)| end.eq_ignore_ascii_case("md"))
    };
    let (paths, objects): (Vec<&str>, Vec<&str>) =
        listing.plain().filter(|(path, _)| is_page(path)).unzip();
    let texts = git::texts(root, &objects)?;
    Ok(Sight {
        pages: paths
            .iter()
            .zip(&texts)
            .map(|(path, text)| page::read(path, text))
            .collect(),
        files: listing
            .plain()
            .filter(|(path, _)| cover::is_source(path))
            .map(|(path, object)| (path.to_owned(), object.to_owned()))
            .collect(),
    })
}
