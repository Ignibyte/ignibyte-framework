//! Which release a program is to be of, and that program started.

use std::env;
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use ignibyte_project::Asked;
use ignibyte_project::Known;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::host;
use ignibyte_project::read;
use ignibyte_project::recorded;
use ignibyte_project::unrecorded;
use rustix::io::FdFlags;
use rustix::io::fcntl_setfd;

use crate::files;
use crate::prefix::Prefix;
use crate::prefix::Unsound;
use crate::prefix::held;
use crate::release::Release;

/// The program of a release that answers a hook.
const GENERATOR: &str = "ignibyte";

/// The programs of one release, each proven, and the folder they are to work in. While it is
/// there, and while a program it became runs, the release cannot be removed.
#[derive(Debug)]
pub struct Pair {
    /// The release.
    pub release: Release,
    /// The project's root, or the folder it was asked for from.
    pub folder: PathBuf,
    held: File,
}

/// The one release of `revision`, of `engine` when it is said.
///
/// # Errors
///
/// `provider-missing`, `usage` when two engines have that commit, and why it is not trusted.
pub(crate) fn pick(
    sound: Vec<Release>,
    unsound: Vec<Unsound>,
    revision: &str,
    engine: Option<&str>,
) -> Result<Release, Refusal> {
    let is_named = |of: Option<&OsStr>, commit: Option<&OsStr>| {
        commit == Some(OsStr::new(revision))
            && engine.is_none_or(|engine| of == Some(OsStr::new(engine)))
    };
    let is_placed =
        |path: &Path| is_named(path.parent().and_then(Path::file_name), path.file_name());
    if let Some(one) = unsound.into_iter().find(|one| is_placed(&one.path)) {
        return Err(one.why);
    }
    let mut all = sound.into_iter().filter(|one| is_placed(&one.path));
    match (all.next(), all.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err(Refusal::new(
            Word::Usage,
            format!("two engines have a release {revision}; say which with `--engine`"),
        )),
        (None, _) => Err(Refusal::new(
            Word::ProviderMissing,
            format!(
                "the release {} is not installed there; install it, for no other is used in its \
                 place, and name it by its whole commit",
                revision.escape_debug()
            ),
        )),
    }
}

/// Refuses the release `chosen` for the folder `start` when that is another's.
fn allowed(asked: &Asked<'_>, chosen: &Release) -> Result<(), Refusal> {
    let its = &chosen.known.provider;
    let refusal = match read(asked) {
        Ok(reading) if reading.document == chosen.known.sha256 => return Ok(()),
        Ok(reading) => {
            return Err(Refusal::new(
                Word::ProviderDiffers,
                format!(
                    "{} is recorded at {} of `{}`, and {} was named; leave the release to the \
                     project",
                    reading.root.display(),
                    reading.revision,
                    reading.engine,
                    its.revision
                ),
            ));
        }
        Err(refusal) => refusal,
    };
    match refusal.word() {
        Word::NoProject => Ok(()),
        Word::Unrecorded => match unrecorded(asked.start, asked.known)? {
            Some(engine) if engine == its.engine => Ok(()),
            engine => Err(Refusal::new(
                Word::EngineDiffers,
                format!(
                    "{} is a project of `{}` by its marks, and the release named is of `{}`",
                    asked.start.display(),
                    engine.unwrap_or_default(),
                    its.engine
                ),
            )),
        },
        _ => Err(refusal),
    }
}

/// The pair for the folder `start`, from the releases in the folder `prefix`: the release
/// `named`, or else the one that the project there is recorded with. Every program of it is
/// held to its document, and none is started.
///
/// # Errors
///
/// What `ignibyte_project::read` refuses; `provider-missing` when the release is not installed;
/// `provider-differs` when the project is recorded with another than the one named;
/// `engine-differs`; `busy` while it is being removed; and what [`Release::prove`] refuses.
pub fn resolve(
    prefix: &Path,
    start: &Path,
    named: Option<&str>,
    engine: Option<&str>,
) -> Result<Pair, Refusal> {
    chosen(prefix, start, named, engine, read)
}

/// The pair for a hook of the app in the folder `start`, whose own the record must be. All is
/// held as [`resolve`] holds it but the lock: a hook builds nothing, and one that refused while
/// the lock is changed would refuse the change that mends it too.
///
/// # Errors
///
/// What [`resolve`] refuses, but for what it says of a lock, and `no-project` when the record is
/// one of a folder above.
pub fn hooked(prefix: &Path, start: &Path) -> Result<Pair, Refusal> {
    let pair = chosen(prefix, start, None, None, recorded)?;
    let start = fs::canonicalize(start).map_err(Refusal::io("find", start))?;
    if pair.folder == start {
        Ok(pair)
    } else {
        Err(Refusal::new(
            Word::NoProject,
            format!(
                "{} has no record of its own, and is inside the project {}; restore the record \
                 from the project's history",
                start.display(),
                pair.folder.display()
            ),
        ))
    }
}

/// Becomes the answer of the app in this folder to a client's hook, `guard` or `after`, by the
/// releases in `prefix`. Comes back with why the call is refused, or with nothing after `after`,
/// when the call is over and there is no one to refuse.
#[must_use = "it comes back only with why nothing was started"]
pub fn hook(prefix: &Path, event: &str) -> Option<Refusal> {
    let refusal = if prefix.is_absolute() {
        here()
            .and_then(|folder| hooked(prefix, &folder))
            .map_or_else(
                |refusal| refusal,
                |pair| pair.run(GENERATOR, &["wf".into(), event.into()]),
            )
    } else {
        Refusal::new(
            Word::Usage,
            "the folder of the releases is no whole path; set `IGNIBYTE_RELEASES` to it where \
             the client is started",
        )
    };
    (event != "after").then_some(refusal)
}

/// The pair for the folder `start`, whose project `reads` reads.
fn chosen(
    prefix: &Path,
    start: &Path,
    named: Option<&str>,
    engine: Option<&str>,
    reads: fn(&Asked<'_>) -> Result<Reading, Refusal>,
) -> Result<Pair, Refusal> {
    let (sound, unsound) = Prefix::open(prefix)?.releases()?;
    let known: Vec<Known> = sound.iter().map(|one| one.known.clone()).collect();
    let engines: Vec<String> = engine.map(str::to_owned).into_iter().collect();
    let target = host();
    let asked = Asked {
        start,
        known: &known,
        engines: &engines,
        root: None,
        tools: &[],
        target: &target,
    };
    let (release, folder) = if let Some(named) = named {
        let its = pick(sound, unsound, named, engine)?;
        allowed(&asked, &its)?;
        let folder = fs::canonicalize(start).map_err(Refusal::io("find", start))?;
        (its, folder)
    } else {
        let reading = reads(&asked).map_err(|refusal| besides(refusal, &unsound))?;
        let its = pick(sound, unsound, &reading.revision, Some(&reading.engine))?;
        (its, reading.root)
    };
    let document = release.document();
    let gone = || {
        Refusal::new(
            Word::ProviderMissing,
            format!("{} was removed meanwhile", release.path.display()),
        )
    };
    let file = files::open(&document)?.ok_or_else(gone)?;
    file.try_lock_shared()
        .map_err(|error| held(error, &release.path, "a writer"))?;
    if !files::is_at(&file, &document)? {
        return Err(gone());
    }
    release.prove()?;
    Ok(Pair {
        release,
        folder,
        held: file,
    })
}

/// `refusal`, and when a release was missed, what is installed and was not trusted.
fn besides(refusal: Refusal, unsound: &[Unsound]) -> Refusal {
    match unsound.first() {
        Some(one) if refusal.word() == Word::ProviderMissing => {
            let says = refusal.to_string();
            let says = says
                .strip_prefix(Word::ProviderMissing.as_str())
                .and_then(|says| says.strip_prefix(": "))
                .unwrap_or(&says);
            Refusal::new(
                Word::ProviderMissing,
                format!(
                    "{says}. {} is there and not trusted: {}",
                    one.path.display(),
                    one.why
                ),
            )
        }
        _ => refusal,
    }
}

/// Whether one of `arguments` would send a program to another folder than the one its release
/// was held to.
#[must_use]
pub fn diverted(arguments: &[OsString]) -> bool {
    arguments
        .iter()
        .any(|one| one == "--root" || one.as_bytes().starts_with(b"--root="))
}

impl Pair {
    /// The program `name` of the release, by its absolute path, to be started with `arguments`
    /// in the folder. It keeps the release from being removed for as long as it runs.
    ///
    /// # Errors
    ///
    /// `usage`, for another program and for an argument that would take it to another folder,
    /// and `unreadable`.
    pub fn command(&self, name: &str, arguments: &[OsString]) -> Result<Command, Refusal> {
        if diverted(arguments) {
            return Err(Refusal::new(
                Word::Usage,
                "`--root` would take the program to a folder its release was not held to; go \
                 there, or name it with `--project`",
            ));
        }
        let programs = self.release.programs();
        let Some(path) = programs.get(name) else {
            let names: Vec<&str> = programs.into_keys().collect();
            return Err(Refusal::new(
                Word::Usage,
                format!(
                    "`{}` is no program of the release; it has `{}`",
                    name.escape_debug(),
                    names.join("`, `")
                ),
            ));
        };
        // The program keeps the lock, for as long as it runs.
        fcntl_setfd(&self.held, FdFlags::empty())
            .map_err(|error| Refusal::io("keep", &self.release.path)(error.into()))?;
        let mut command = Command::new(path);
        command.args(arguments).current_dir(&self.folder);
        Ok(command)
    }

    /// Becomes the program `name` of the release, with `arguments`, in the folder. This process
    /// is then that program, by its absolute path; `PATH` was not asked, and is handed on as
    /// it is. It comes back only when nothing was started.
    #[must_use = "it comes back only with why nothing was started"]
    pub fn run(&self, name: &str, arguments: &[OsString]) -> Refusal {
        match self.command(name, arguments) {
            Ok(mut command) => {
                let error = command.exec();
                Refusal::io("start", Path::new(command.get_program()))(error)
            }
            Err(refusal) => refusal,
        }
    }
}

/// The folder this was started in.
///
/// # Errors
///
/// `unreadable`.
pub fn here() -> Result<PathBuf, Refusal> {
    env::current_dir().map_err(Refusal::io("find", Path::new(".")))
}
