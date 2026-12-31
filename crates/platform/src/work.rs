//! What is asked of the engine a project is of: a new one, a portable word, the release's own
//! words, and a lock that changed.

use std::ffi::OsString;
use std::fs;
use std::path;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_adapter::ENGINE;
use ignibyte_pair::here;
use ignibyte_pair::resolve;
use ignibyte_project::Asked;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::host;
use serde_json::Map;
use serde_json::Value;

use crate::ask;
use crate::ask::Answer;
use crate::ask::Identity;
use crate::engines::Engines;
use crate::fault::Fault;
use crate::fault::Word;
use crate::fault::usage;
use crate::home::Home;
use crate::paths;
use crate::said::Told;

/// The exit code of what was begun and is not as it was asked for.
const FAILED: u8 = 1;

/// The release's program that answers its own words.
const GENERATOR: &str = "ignibyte";

/// A project to make.
#[derive(Debug, Default)]
pub struct New {
    /// Its folder, which is not there.
    pub folder: PathBuf,
    /// Its engine.
    pub engine: String,
    /// The release, by its commit, in place of the chosen one.
    pub release: Option<String>,
    /// A checkout of the starter, in place of the download.
    pub starter: Option<PathBuf>,
    /// Whether no network is to be used.
    pub is_offline: bool,
}

/// A portable word, by the protocol's own name of its operation, and what it is given.
#[derive(Debug, Default)]
pub struct Task {
    /// The operation.
    pub operation: &'static str,
    /// The engine that is meant, when it is said.
    pub engine: Option<String>,
    /// The words given to the release, for an operation that takes them.
    pub arguments: Option<Vec<String>>,
    /// Whether nothing is to be written.
    pub is_preview: bool,
    /// Whether no network is to be used.
    pub is_offline: bool,
}

/// Refuses `answer` when it tells of another project than `reading`, by any part of who that is,
/// and when it was done and tells of none.
fn held(answer: &Answer, reading: &Reading) -> Result<(), Fault> {
    let is_its = answer
        .project
        .as_ref()
        .map_or(!answer.ok, |its| *its == Identity::of(reading));
    if is_its {
        return Ok(());
    }
    Err(Fault::told(
        Word::Failed.as_str(),
        format!(
            "the adapter of `{}` did not answer of the project at {} as it is recorded; look at \
             what it wrote",
            reading.engine,
            reading.root.display()
        ),
        FAILED,
    ))
}

/// Holds the new project at `root` to its own record: it is one of the release `release` of
/// `engine`, with its lock, whatever the adapter said.
fn made(engines: &Engines, root: &Path, engine: &str, release: &str) -> Result<Reading, Fault> {
    let unrecorded = |why: String| {
        Fault::told(
            ignibyte_adapter::Word::UnrecordedAfter.as_str(),
            format!(
                "the adapter of `{engine}` says that it made {}, and {why}; look at what it wrote",
                root.display()
            ),
            FAILED,
        )
    };
    let reading = engines
        .project(root, Some(engine), /* is_locked */ true)
        .map_err(|refusal| unrecorded(format!("its record is refused: {refusal}")))?;
    if reading.root == root && reading.revision == release {
        return Ok(reading);
    }
    Err(unrecorded(format!(
        "{} is recorded, with {}",
        reading.root.display(),
        reading.revision
    )))
}

/// Refuses the folder `into` inside a project of any engine, sound or not.
fn outside(engines: &Engines, into: &Path) -> Result<(), Refusal> {
    let refusal = match engines.project(into, None, /* is_locked */ false) {
        Ok(reading) => {
            return Err(Refusal::new(
                Its::Ambiguous,
                format!(
                    "{} is in the project {}; make the new one beside it",
                    into.display(),
                    reading.root.display()
                ),
            ));
        }
        Err(refusal) => refusal,
    };
    match refusal.word() {
        Its::NoProject => Ok(()),
        Its::Unrecorded => Err(Refusal::new(
            Its::Ambiguous,
            format!(
                "{} is in a project; make the new one beside it",
                into.display()
            ),
        )),
        _ => Err(refusal),
    }
}

/// Makes the project `new` by the release that is chosen for its engine, or by the one it names.
///
/// # Errors
///
/// `provider-missing` when no release of the engine is there, `ambiguous` inside a project,
/// `unsafe-path` inside the installation,
/// `exists`, `unrecorded-after` when the project that was made has no record that holds, and what
/// [`work`] refuses.
pub fn make(home: &Home, new: &New) -> Result<Told, Fault> {
    let engines = Engines::of(home)?;
    let engine = new.engine.as_str();
    let release = new
        .release
        .as_deref()
        .or_else(|| engines.choices.release_of(engine))
        .ok_or_else(|| {
            let known: Vec<&str> = engines.choices.engines().collect();
            Refusal::new(
                Its::ProviderMissing,
                format!(
                    "no release of `{}` is installed; there is `{}`, and none is used in its place",
                    engine.escape_debug(),
                    known.join("`, `")
                ),
            )
        })?;
    let adapter = engines.adapter(engine, release)?;
    let folder = path::absolute(&new.folder).map_err(Refusal::io("find", &new.folder))?;
    let (Some(above), Some(name)) = (folder.parent(), folder.file_name()) else {
        return Err(usage(format!("{} names no new folder", folder.display())));
    };
    let into = fs::canonicalize(above).map_err(Refusal::io("find", above))?;
    let root = into.join(name);
    if fs::symlink_metadata(&root).is_ok() {
        return Err(Refusal::new(
            Its::Exists,
            format!(
                "{} is there, and is not written over; choose another name",
                root.display()
            ),
        )
        .into());
    }
    if into.starts_with(home.path()) {
        return Err(Refusal::new(
            Its::UnsafePath,
            format!(
                "{} is in the installation itself; make the project somewhere else",
                into.display()
            ),
        )
        .into());
    }
    outside(&engines, &into)?;
    let mut fields = Map::new();
    fields.insert("engine".to_owned(), engine.into());
    fields.insert("release".to_owned(), release.into());
    fields.insert("into".to_owned(), paths::text(&into)?.into());
    fields.insert("name".to_owned(), paths::text(Path::new(name))?.into());
    if let Some(starter) = &new.starter {
        let starter = fs::canonicalize(starter).map_err(Refusal::io("find", starter))?;
        fields.insert("starter".to_owned(), paths::text(&starter)?.into());
    }
    if new.is_offline {
        fields.insert("offline".to_owned(), true.into());
    }
    let answer = ask::ask(&adapter, "create", fields)?;
    // One that was refused tells of no project, unless it is there.
    if answer.ok || answer.project.is_some() {
        held(&answer, &made(&engines, &root, engine, release)?)?;
    }
    Ok(Told::of(answer))
}

/// Does `task` in the project this is started in, by the release it is recorded with.
///
/// # Errors
///
/// What `ignibyte_project::read` refuses, `adapter-missing`, `adapter-differs`, and `failed`
/// when the adapter gave no answer. What it answered is no error here.
pub fn work(home: &Home, task: &Task) -> Result<Told, Fault> {
    let engines = Engines::of(home)?;
    let reading = engines.project(&here()?, task.engine.as_deref(), /* is_locked */ true)?;
    let mut fields = Map::new();
    if let Some(arguments) = &task.arguments {
        fields.insert("arguments".to_owned(), arguments.clone().into());
    }
    if task.is_preview {
        fields.insert("preview".to_owned(), true.into());
    }
    if task.is_offline {
        fields.insert("offline".to_owned(), true.into());
    }
    asked(&engines, &reading, task.operation, fields).map(Told::of)
}

/// Asks the adapter of the project `reading` to do `operation` with `fields` in it.
pub(crate) fn asked(
    engines: &Engines,
    reading: &Reading,
    operation: &str,
    mut fields: Map<String, Value>,
) -> Result<Answer, Fault> {
    let adapter = engines.adapter(&reading.engine, &reading.revision)?;
    fields.insert("engine".to_owned(), reading.engine.as_str().into());
    fields.insert("project".to_owned(), paths::text(&reading.root)?.into());
    let answer = ask::ask(&adapter, operation, fields)?;
    held(&answer, reading)?;
    Ok(answer)
}

/// Becomes the answer of the app in this folder to a client's hook, `guard` or `after`. The app is
/// recognized as for any other word, by the marks of every engine there is here, and then held as
/// `ignibyte-pair` holds it. Comes back with why the call is refused, or with nothing after
/// `after`, which has no one to refuse.
#[must_use = "it comes back only with why nothing was started"]
pub fn hook(home: &Home, event: &str) -> Option<Fault> {
    let refusal = match hooked(home) {
        Ok(()) => ignibyte_pair::hook(&home.releases(), event).map(Fault::from),
        Err(fault) => Some(fault),
    };
    refusal.filter(|_| event != "after")
}

/// Refuses the hook of what is not an app of the Rust engine alone.
fn hooked(home: &Home) -> Result<(), Fault> {
    let reading = Engines::of(home)?.project(&here()?, None, /* is_locked */ false)?;
    if reading.engine == ENGINE {
        return Ok(());
    }
    Err(Refusal::new(
        Its::EngineDiffers,
        format!(
            "{} is a project of `{}`, and these hooks are of `{ENGINE}`",
            reading.root.display(),
            reading.engine
        ),
    )
    .into())
}

/// Becomes the program of the release that the project in this folder is recorded with, given
/// `arguments` as they are. Comes back only with why nothing was started, or with nothing after
/// `wf after`, which has no one to refuse.
#[must_use = "it comes back only with why nothing was started"]
pub fn pass(home: &Home, arguments: &[OsString]) -> Option<Fault> {
    if let [word, event] = arguments
        && word == "wf"
        && let Some(event) = ["guard", "after"].into_iter().find(|one| event == one)
    {
        return hook(home, event);
    }
    Some(match passed(home, arguments) {
        Ok(refusal) => refusal.into(),
        Err(fault) => fault,
    })
}

/// Why the release's program was not started.
fn passed(home: &Home, arguments: &[OsString]) -> Result<Refusal, Fault> {
    let engines = Engines::of(home)?;
    let reading = engines.project(&here()?, None, /* is_locked */ false)?;
    if reading.engine != ENGINE {
        let word = arguments.first().map(|word| word.to_string_lossy());
        return Err(usage(format!(
            "`{}` is no word of this command, and {} is a project of `{}`, which is worked on by \
             `build`, `check`, `scaffold` and `flow`",
            word.unwrap_or_default().escape_debug(),
            reading.root.display(),
            reading.engine
        )));
    }
    let pair = resolve(&home.releases(), &reading.root, None, Some(ENGINE))?;
    Ok(pair.run(GENERATOR, arguments))
}

/// Takes the lock there is now for the project this is started in, whose record was reviewed as
/// `was`, the SHA-256 of its file. Says what is so now.
///
/// # Errors
///
/// What `ignibyte_project::relock` refuses, and a release that is not sound.
pub fn relock(home: &Home, was: &str) -> Result<String, Fault> {
    let engines = Engines::of(home)?;
    let reading = engines.project(&here()?, None, /* is_locked */ false)?;
    engines.sound(&reading.engine, &reading.revision)?;
    let known = engines.known();
    let asked = Asked {
        start: &reading.root,
        known: &known,
        engines: &[],
        root: None,
        tools: &[],
        target: &host(),
    };
    let (now, is_new) = ignibyte_project::relock(&asked, was)?;
    Ok(if is_new {
        format!(
            "the lock {} is recorded; commit `.ignibyte/project.json` with it",
            now.lock.sha256
        )
    } else {
        "the lock is the recorded one; nothing was written".to_owned()
    })
}
