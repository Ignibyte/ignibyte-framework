//! Finds a project, and holds what it says of itself to the bytes there are.

use std::env::consts;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use serde::Serialize;

use crate::lock;
use crate::marks::Engines;
use crate::marks::Look;
use crate::profile::LOCK;
use crate::project::MOST;
use crate::project::PATH;
use crate::project::Project;
use crate::provider;
use crate::provider::Known;
use crate::provider::Place;
use crate::refusal::Refusal;
use crate::refusal::Word;
use crate::safe;

/// The schema of what [`read`] answers.
const SCHEMA: &str = "ignibyte.reading/1";

/// What is asked of a project. Every path in it is the caller's own: a project names none.
#[derive(Debug)]
pub struct Asked<'given> {
    /// A folder of the project, or the project.
    pub start: &'given Path,
    /// The releases there are to choose from.
    pub known: &'given [Known],
    /// The engine the caller means to use, each time it was said.
    pub engines: &'given [String],
    /// The folder of the recorded release, for a lock that is the release's.
    pub root: Option<&'given Path>,
    /// Each program the caller would run, by its name.
    pub tools: &'given [(String, PathBuf)],
    /// The system and the processor those are for.
    pub target: &'given str,
}

/// How far a fact was held to bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Evidence {
    /// The bytes were hashed, and are the release's.
    Verified,
    /// The release says what they are, and none were given.
    NotGiven,
    /// The release does not say what they are.
    Unpinned,
}

/// Whether all the programs of a release were held to their bytes together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pair {
    /// Each one was.
    Verified,
    /// One was not, so nothing is said of the set.
    Unverified,
}

/// A program of the project's release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Used {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// The commit it was built from.
    pub revision: String,
    /// Whether the file given is it.
    pub evidence: Evidence,
}

/// The project's lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    /// Whose it is.
    pub at: Place,
    /// Where it is.
    pub path: String,
    /// The SHA-256 of its bytes.
    pub sha256: String,
    /// Whether they were hashed now.
    pub evidence: Evidence,
}

/// A project that holds together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading {
    /// `ignibyte.reading/1`.
    pub schema: &'static str,
    /// Its folder.
    pub root: PathBuf,
    /// The SHA-256 of its file, which `relock --was` takes.
    pub file: String,
    /// Its id.
    pub id: String,
    /// Its engine.
    pub engine: String,
    /// The provider's name.
    pub provider: String,
    /// The provider's commit.
    pub revision: String,
    /// The SHA-256 of the release's document.
    pub document: String,
    /// The release's programs.
    pub tools: Vec<Used>,
    /// Whether each of them was held to its bytes.
    pub pair: Pair,
    /// Its lock.
    pub lock: Seen,
    /// The engines whose marks were looked for: the catalog's, and those of the releases given.
    pub known: Vec<String>,
}

/// A project whose file, engine and release agree. Its lock and its tools are not read yet.
#[derive(Debug)]
pub(crate) struct Proven<'known> {
    pub(crate) root: PathBuf,
    pub(crate) bytes: Vec<u8>,
    pub(crate) project: Project,
    pub(crate) known: &'known Known,
    pub(crate) engines: Vec<String>,
}

/// The system and the processor this runs on, as a release's document names them.
#[must_use]
pub fn host() -> String {
    format!("{}-{}", consts::OS, consts::ARCH)
}

/// The one engine that was asked for, if any was.
///
/// # Errors
///
/// `engine-differs`, when two were.
pub(crate) fn agreed(engines: &[String]) -> Result<Option<&str>, Refusal> {
    let mut asked = engines.iter();
    let first = asked.next();
    match asked.find(|one| Some(*one) != first) {
        Some(other) => Err(Refusal::new(
            Word::EngineDiffers,
            format!(
                "`{}` and `{}` were both asked for; ask for one",
                first.map_or("", String::as_str).escape_debug(),
                other.escape_debug()
            ),
        )),
        None => Ok(first.map(String::as_str)),
    }
}

/// The nearest folder from `start` up that shows anything of a project, and what it shows.
pub(crate) fn nearest(start: &Path, engines: &Engines) -> Result<Option<(PathBuf, Look)>, Refusal> {
    for folder in start.ancestors() {
        let look = Look::at(folder, engines)?;
        if look.is_root() {
            return Ok(Some((folder.to_owned(), look)));
        }
    }
    Ok(None)
}

/// Refuses the folder `root` inside another project.
pub(crate) fn alone(root: &Path, engines: &Engines) -> Result<(), Refusal> {
    let Some(above) = root.parent() else {
        return Ok(());
    };
    match nearest(above, engines)? {
        None => Ok(()),
        Some((outer, _)) => Err(Refusal::new(
            Word::Ambiguous,
            format!(
                "{} has no file of its own, and is inside the project {}; move one of them out",
                root.display(),
                outer.display()
            ),
        )),
    }
}

/// Finds the project of `start`, and holds its file to the releases `known`.
pub(crate) fn prove<'known>(
    start: &Path,
    known: &'known [Known],
    engines_asked: &[String],
) -> Result<Proven<'known>, Refusal> {
    let asked = agreed(engines_asked)?;
    let known = provider::each_once(known)?;
    let engines = Engines::of(&known)?;
    let start = fs::canonicalize(start).map_err(Refusal::io("find", start))?;
    let Some((root, mut look)) = nearest(&start, &engines)? else {
        return Err(Refusal::new(
            Word::NoProject,
            format!(
                "nothing in {} or above it is a project of {}; go into one, or record it",
                start.display(),
                engines.names().join(" or ")
            ),
        ));
    };
    if !look.is_recorded {
        look.safe()?;
        alone(&root, &engines)?;
        let engine = look.engine(&root)?.unwrap_or_default();
        return Err(Refusal::new(
            Word::Unrecorded,
            format!(
                "{} is a project of `{engine}` by its marks, and has no `{PATH}`; find out which \
                 release made it, then `ignibyte-project record` it with that release",
                root.display()
            ),
        ));
    }
    let Some(bytes) = safe::within(&root, PATH, MOST)? else {
        return Err(Refusal::new(
            Word::Changed,
            format!("`{PATH}` is gone since it was seen; ask again"),
        ));
    };
    let project = Project::from_bytes(&bytes)?;
    if let Some(asked) = asked
        && asked != project.engine
    {
        return Err(Refusal::new(
            Word::EngineDiffers,
            format!(
                "{} is of `{}`, and `{}` was asked for; leave the engine out, or make a new \
                 project with the other",
                root.display(),
                project.engine,
                asked.escape_debug()
            ),
        ));
    }
    look.safe()?;
    look.only(&project.engine, &root)?;
    let known_one = known
        .iter()
        .find(|one| {
            let its = &one.provider;
            its.engine == project.engine
                && its.name == project.provider.name
                && its.revision == project.provider.revision
        })
        .ok_or_else(|| {
            Refusal::new(
                Word::ProviderMissing,
                format!(
                    "{} is of `{}` at {}, which was not given; install that release, for no other \
                     is used in its place",
                    root.display(),
                    project.provider.name,
                    project.provider.revision
                ),
            )
        })?;
    agrees(&project, known_one)?;
    Ok(Proven {
        root,
        bytes,
        project,
        known: known_one,
        engines: engines.names(),
    })
}

/// Holds what the project's file repeats of its release to the release's document.
fn agrees(project: &Project, known: &Known) -> Result<(), Refusal> {
    let sha256 = known
        .provider
        .lock
        .sha256
        .as_ref()
        .unwrap_or(&project.lock.sha256);
    let its = Project::of(known, project.id.clone(), sha256.clone());
    if its == *project {
        return Ok(());
    }
    Err(Refusal::new(
        Word::ProviderDiffers,
        format!(
            "`{PATH}` and the document of `{}` at {} disagree; give the document the project was \
             recorded with, or restore the file from the project's history",
            known.provider.name, known.provider.revision
        ),
    ))
}

/// The SHA-256 of the lock there is now, once the engine's packages in it are the release's.
/// `None` for a release's own lock with no folder given.
///
/// # Errors
///
/// `usage`, `lock-missing`, `packages-differ`, `malformed`, `unsafe-path` and `unreadable`.
pub(crate) fn lock_now(
    known: &Known,
    project: &Path,
    root: Option<&Path>,
) -> Result<Option<String>, Refusal> {
    let lock = &known.provider.lock;
    let folder = match (lock.at, root) {
        (Place::Project, None) => project,
        (Place::Provider, Some(root)) => root,
        (Place::Provider, None) => return Ok(None),
        (Place::Project, Some(_)) => {
            return Err(Refusal::new(
                Word::Usage,
                "`--root` is for a release with a lock of its own, and this one has none",
            ));
        }
    };
    let what = folder.join(&lock.path).display().to_string();
    let Some(bytes) = safe::within(folder, &lock.path, LOCK)? else {
        return Err(Refusal::new(
            Word::LockMissing,
            format!(
                "{what} is not there; the engine's own build writes it, or the project's history \
                 has it"
            ),
        ));
    };
    lock::hold(lock, &lock::packages(lock, &bytes, &what)?, &what)?;
    Ok(Some(safe::sha256(&bytes)))
}

/// The engine whose marks the project of `start` has, when it has no file of its own. `None`
/// when it has one, and when there is no project.
///
/// # Errors
///
/// `ambiguous`, `provider-differs`, `unsafe-path` and `unreadable`.
pub fn unrecorded(start: &Path, known: &[Known]) -> Result<Option<String>, Refusal> {
    let engines = Engines::of(&provider::each_once(known)?)?;
    let start = fs::canonicalize(start).map_err(Refusal::io("find", start))?;
    match nearest(&start, &engines)? {
        Some((root, look)) if !look.is_recorded => Ok(look.engine(&root)?.map(str::to_owned)),
        _ => Ok(None),
    }
}

/// Reads the project `asked` of, and holds its lock and the programs given to their bytes.
/// It writes nothing and runs nothing.
///
/// # Errors
///
/// A [`Refusal`], by the order of `CONTRACT.md`.
pub fn read(asked: &Asked<'_>) -> Result<Reading, Refusal> {
    let proven = prove(asked.start, asked.known, asked.engines)?;
    let now = lock_now(proven.known, &proven.root, asked.root)?;
    let was = &proven.project.lock.sha256;
    if let Some(now) = &now
        && now != was
    {
        let file = safe::sha256(&proven.bytes);
        return Err(Refusal::new(
            Word::LockDiffers,
            match proven.project.lock.at {
                Place::Project => format!(
                    "`{}` is {now}, and {was} is recorded, with the same packages of the \
                     engine's; look at what changed, then `ignibyte-project relock --was {file}`",
                    proven.project.lock.path
                ),
                Place::Provider => format!(
                    "the release's `{}` is {now}, and {was} is recorded; restore the release",
                    proven.project.lock.path
                ),
            },
        ));
    }
    let tools = used(proven.known, asked)?;
    Ok(answer(proven, now.is_some(), tools))
}

/// Reads the project `asked` of as [`read`] does, but for its lock, which it leaves unread and
/// says so. It is for a caller that builds nothing with what is locked, and that has to answer
/// while the lock is being changed. It writes nothing and runs nothing.
///
/// # Errors
///
/// What [`read`] refuses, but for what it says of a lock.
pub fn recorded(asked: &Asked<'_>) -> Result<Reading, Refusal> {
    let proven = prove(asked.start, asked.known, asked.engines)?;
    let tools = used(proven.known, asked)?;
    Ok(answer(proven, /* is_hashed */ false, tools))
}

/// What is said of `proven`.
pub(crate) fn answer(proven: Proven<'_>, is_hashed: bool, tools: Vec<Used>) -> Reading {
    let its = proven.project;
    let is_pair = tools.iter().all(|tool| tool.evidence == Evidence::Verified);
    Reading {
        schema: SCHEMA,
        root: proven.root,
        file: safe::sha256(&proven.bytes),
        id: its.id,
        engine: its.engine,
        provider: its.provider.name,
        revision: its.provider.revision,
        document: its.provider.sha256,
        tools,
        pair: if is_pair {
            Pair::Verified
        } else {
            Pair::Unverified
        },
        lock: Seen {
            at: its.lock.at,
            path: its.lock.path,
            sha256: its.lock.sha256,
            evidence: if is_hashed {
                Evidence::Verified
            } else {
                Evidence::NotGiven
            },
        },
        known: proven.engines,
    }
}

/// The programs of the release `known`, each held to the file that was given for it.
pub(crate) fn used(known: &Known, asked: &Asked<'_>) -> Result<Vec<Used>, Refusal> {
    let its = &known.provider.tools;
    for (at, (name, _)) in asked.tools.iter().enumerate() {
        let is_twice = asked
            .tools
            .iter()
            .skip(at + 1)
            .any(|(other, _)| other == name);
        if is_twice || !its.iter().any(|tool| tool.name == *name) {
            return Err(Refusal::new(
                Word::Usage,
                format!(
                    "`{}` is given twice, or is no program of the project's release",
                    name.escape_debug()
                ),
            ));
        }
    }
    let mut used = Vec::new();
    for tool in its {
        let given = asked.tools.iter().find(|(name, _)| *name == tool.name);
        let build = tool
            .builds
            .iter()
            .find(|build| build.target == asked.target);
        let evidence = match (given, build) {
            (None, None) => Evidence::Unpinned,
            (None, Some(_)) => Evidence::NotGiven,
            (Some((name, path)), build) => {
                let Some(sha256) = safe::sha256_of(path)? else {
                    return Err(Refusal::new(
                        Word::ToolMissing,
                        format!(
                            "`{name}` is not at {}; install the project's release, for no other \
                             is used in its place",
                            path.display()
                        ),
                    ));
                };
                let Some(build) = build else {
                    return Err(Refusal::new(
                        Word::ToolUnpinned,
                        format!(
                            "the release names no build of `{name}` for {}, so {} cannot be told \
                             for it; ask its owner for one",
                            asked.target.escape_debug(),
                            path.display()
                        ),
                    ));
                };
                if build.sha256 != sha256 {
                    return Err(Refusal::new(
                        Word::ToolDiffers,
                        format!(
                            "`{name}` at {} is {sha256}, and the release's is {}; use the \
                             release's own",
                            path.display(),
                            build.sha256
                        ),
                    ));
                }
                Evidence::Verified
            }
        };
        used.push(Used {
            name: tool.name.clone(),
            version: tool.version.clone(),
            revision: tool.revision.clone(),
            evidence,
        });
    }
    Ok(used)
}
