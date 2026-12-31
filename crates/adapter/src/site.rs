//! The project a request is of, with its release proven, and held while it is worked on.

use std::ffi::OsString;
use std::fs::File;
use std::fs::TryLockError;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use ignibyte_pair::Pair;
use ignibyte_pair::Prefix;
use ignibyte_pair::Release;
use ignibyte_pair::resolve;
use ignibyte_project::Asked;
use ignibyte_project::Known;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::host;
use ignibyte_project::read;
use rustix::fs::Mode;
use rustix::fs::OFlags;
use rustix::io::FdFlags;
use rustix::io::fcntl_setfd;
use serde_json::Value;
use serde_json::json;

use crate::fault::Fault;
use crate::report::Effect;
use crate::report::Report;
use crate::run::Ran;
use crate::surroundings::Surroundings;

/// The engine this adapter is of.
pub(crate) const ENGINE: &str = "rust";

/// The release's program that does the work.
pub(crate) const GENERATOR: &str = "ignibyte";

/// The folder of a project's record, which its writers lock.
const FOLDER: &str = ".ignibyte";

/// Whether an operation may write to the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    /// It reads alone, and no other may write meanwhile.
    Reads,
    /// It writes, and no other may meanwhile.
    Writes,
}

/// A project whose record, lock and release were held to their bytes.
#[derive(Debug)]
pub(crate) struct Site {
    /// Its release.
    pub(crate) pair: Pair,
    /// What its record says.
    pub(crate) reading: Reading,
    /// Its record's folder, locked for as long as this or a program it started runs.
    _held: File,
}

/// The releases in the folder `prefix`.
pub(crate) fn known(prefix: &Path) -> Result<Vec<Known>, Refusal> {
    let (sound, _) = Prefix::open(prefix)?.releases()?;
    Ok(sound.into_iter().map(|one| one.known).collect())
}

/// What `reads` finds of the project of `start`, by the releases `known`.
pub(crate) fn reading(
    start: &Path,
    known: &[Known],
    reads: fn(&Asked<'_>) -> Result<Reading, Refusal>,
) -> Result<Reading, Refusal> {
    reads(&Asked {
        start,
        known,
        engines: &[],
        root: None,
        tools: &[],
        target: &host(),
    })
}

/// Refuses an engine that this adapter is not of.
pub(crate) fn ours(engine: &str) -> Result<(), Refusal> {
    if engine == ENGINE {
        return Ok(());
    }
    Err(Refusal::new(
        Word::EngineDiffers,
        format!(
            "this adapter is of `{ENGINE}`, and not of `{}`; ask that engine's own",
            engine.escape_debug()
        ),
    ))
}

/// The SHA-256 that `release` says its program `name` has here, which it was held to.
pub(crate) fn sha256<'release>(release: &'release Release, name: &str) -> Option<&'release str> {
    let tools = &release.known.provider.tools;
    let target = host();
    let its = tools.iter().find(|tool| tool.name == name)?;
    let build = its.builds.iter().find(|build| build.target == target)?;
    Some(&build.sha256)
}

/// Runs the generator of `pair` with `arguments`, by its absolute path, as `runs` does.
pub(crate) fn generator(
    pair: &Pair,
    arguments: &[String],
    surroundings: &Surroundings,
    report: &mut Report,
    effect: Effect,
    runs: Runs,
) -> Result<Ran, Fault> {
    let given: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let mut command = pair.command(GENERATOR, &given)?;
    surroundings.give(&mut command);
    runs(
        report,
        GENERATOR,
        sha256(&pair.release, GENERATOR),
        command,
        effect,
    )
}

/// [`whole`](crate::run::whole) or [`document`](crate::run::document).
pub(crate) type Runs = fn(&mut Report, &str, Option<&str>, Command, Effect) -> Result<Ran, Fault>;

/// Locks the record's folder of the project at `root` for `its_use`, and lets the programs that
/// are started keep it.
fn hold(root: &Path, its_use: Use) -> Result<File, Refusal> {
    let path: PathBuf = root.join(FOLDER);
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let folder = rustix::fs::open(&path, flags, Mode::empty())
        .map(File::from)
        .map_err(|error| Refusal::io("open", &path)(error.into()))?;
    let locked = match its_use {
        Use::Reads => folder.try_lock_shared(),
        Use::Writes => folder.try_lock(),
    };
    match locked {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(Refusal::new(
                Word::Busy,
                format!(
                    "another operation works on {}; ask again when it is over",
                    root.display()
                ),
            ));
        }
        Err(TryLockError::Error(error)) => return Err(Refusal::io("lock", &path)(error)),
    }
    fcntl_setfd(&folder, FdFlags::empty())
        .map_err(|error| Refusal::io("keep", &path)(error.into()))?;
    Ok(folder)
}

impl Site {
    /// The project of the folder `start`, by the releases in `prefix`, of `engine`.
    ///
    /// # Errors
    ///
    /// What `ignibyte_pair::resolve` refuses, `busy` while another writes to it, and `changed`
    /// when its record did meanwhile.
    pub(crate) fn open(
        prefix: &Path,
        start: &Path,
        engine: Option<&str>,
        its_use: Use,
        report: &mut Report,
    ) -> Result<Self, Refusal> {
        let pair = resolve(prefix, start, None, engine)?;
        ours(&pair.release.known.provider.engine)?;
        let held = hold(&pair.folder, its_use)?;
        // Read again under the lock: another may have written until it was held.
        let reading = reading(&pair.folder, &known(prefix)?, read)?;
        if reading.root != pair.folder || reading.document != pair.release.known.sha256 {
            return Err(Refusal::new(
                Word::Changed,
                format!(
                    "the record of {} changed as it was read; ask again",
                    pair.folder.display()
                ),
            ));
        }
        report.of(&reading);
        Ok(Self {
            pair,
            reading,
            _held: held,
        })
    }

    /// Its folder.
    pub(crate) fn root(&self) -> &Path {
        &self.pair.folder
    }

    /// Runs the release's generator in it, as [`generator`] does.
    pub(crate) fn run(
        &self,
        arguments: &[String],
        surroundings: &Surroundings,
        report: &mut Report,
        effect: Effect,
        runs: Runs,
    ) -> Result<Ran, Fault> {
        generator(&self.pair, arguments, surroundings, report, effect, runs)
    }

    /// Whether the lock is still the recorded one.
    pub(crate) fn lock(&self) -> Value {
        lock(self.root(), &self.pair.release.known, &self.reading)
    }
}

/// What is so of the lock of the project at `root`, which `recorded` tells of: `recorded`, or the
/// word by which an operation would refuse it.
pub(crate) fn lock(root: &Path, release: &Known, recorded: &Reading) -> Value {
    let path = &recorded.lock.path;
    match reading(root, std::slice::from_ref(release), read) {
        Ok(now) => json!({ "path": path, "state": "recorded", "sha256": now.lock.sha256 }),
        Err(refusal) => {
            let fault = Fault::from(refusal);
            json!({
                "path": path,
                "state": fault.word(),
                "sha256": recorded.lock.sha256,
                "says": fault.says(),
            })
        }
    }
}
