//! The records on disk: `runs/<name>.run.jsonl`, one for each run, kept in
//! the app's repository with the change it is of.

use std::fs;
use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::Path;

use rustal_wf::Event;
use rustal_wf::Log;
use rustal_wf::Run;
use rustal_wf::Standing;

use crate::engine;
use crate::error::Error;
use crate::rules;

/// The folder of the records.
pub(crate) const RUNS: &str = "runs";

/// What a record's file name ends in.
const SUFFIX: &str = ".run.jsonl";

/// The path, in the app, of the record of the run `name`.
pub(crate) fn path(name: &str) -> String {
    format!("{RUNS}/{name}{SUFFIX}")
}

/// The record of the run `name`, empty when there is none.
///
/// # Errors
///
/// [`Error::Refused`] naming the record when it breaks a law, or is not its
/// run's.
pub(crate) fn load(root: &Path, name: &str) -> Result<Log, Error> {
    held(&text(root, &path(name))?, name)
}

/// The text of `path`, a file of [`RUNS`], empty when there is none.
///
/// # Errors
///
/// [`Error::Io`] when it cannot be locked or read.
pub(super) fn text(root: &Path, path: &str) -> Result<String, Error> {
    match File::open(root.join(path)) {
        // Read under a shared lock, so no line is read half written.
        Ok(mut file) => {
            file.lock_shared()
                .map_err(Error::io(format!("lock {path}")))?;
            whole(&mut file, path)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(Error::io(format!("read {path}"))(error)),
    }
}

/// The text of `file`, the record at `path`, from its start.
fn whole(file: &mut File, path: &str) -> Result<String, Error> {
    use std::io::Read as _;

    let mut text = String::new();
    file.read_to_string(&mut text)
        .map_err(Error::io(format!("read {path}")))?;
    Ok(text)
}

/// The record of the run `name` that `text` holds.
///
/// # Errors
///
/// [`Error::Refused`] naming the record when it breaks a law, or is not its
/// run's.
fn held(text: &str, name: &str) -> Result<Log, Error> {
    let path = path(name);
    let log = Log::read(text)
        .map_err(|broken| Error::Refused(format!("{path} is not a run's record: {broken}")))?;
    match log.run() {
        Some(run) if run.name() != name => Err(Error::Refused(format!(
            "{path} is the record of the run `{}`",
            run.name()
        ))),
        _ => Ok(log),
    }
}

/// The names of the runs that have a record, in order.
///
/// # Errors
///
/// [`Error::Io`] when the folder cannot be listed.
pub(super) fn names(root: &Path) -> Result<Vec<String>, Error> {
    engine::stems(&root.join(RUNS), SUFFIX)
}

/// Every run as its record leaves it, in the order of their names.
///
/// # Errors
///
/// What [`load`] returns for any record.
pub(crate) fn all(root: &Path) -> Result<Vec<Run>, Error> {
    let mut out = Vec::new();
    for name in engine::stems(&root.join(RUNS), SUFFIX)? {
        out.extend(load(root, &name)?.run().cloned());
    }
    Ok(out)
}

/// The text of each record on disk, in the order of their names.
///
/// # Errors
///
/// [`Error::Io`] when one cannot be read.
pub(crate) fn texts(root: &Path) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    for name in engine::stems(&root.join(RUNS), SUFFIX)? {
        out.extend(engine::read(&root.join(path(&name)))?);
    }
    Ok(out)
}

/// The open run, its record and the phase it is at; none when no run is.
///
/// # Errors
///
/// What [`load`] returns for any record, and [`Error::Refused`] when two
/// runs are open.
pub(crate) fn open(root: &Path) -> Result<Option<(Run, Log)>, Error> {
    let mut found: Option<(Run, Log)> = None;
    for name in engine::stems(&root.join(RUNS), SUFFIX)? {
        let log = load(root, &name)?;
        let Some(run) = log
            .run()
            .filter(|run| matches!(run.standing(), Standing::At(_)))
            .cloned()
        else {
            continue;
        };
        if let Some((other, _)) = &found {
            return Err(Error::Refused(format!(
                "two runs are open, `{}` and `{name}`; abandon one",
                other.name()
            )));
        }
        found = Some((run, log));
    }
    Ok(found)
}

/// Adds `event` to the record of the run `name` on disk, and leaves `log` as
/// that record then is. The record is locked while it is read again and
/// written, so another `ignibyte wf` that wrote since `log` was read, such as a
/// note made while a pass ran, is kept, and the event is judged by the laws
/// against the record as it is.
///
/// # Errors
///
/// [`Error::Refused`] with the law the event breaks, what [`load`] returns,
/// and [`Error::Io`] when the record cannot be locked or the line written.
pub(crate) fn add(root: &Path, name: &str, log: &mut Log, event: Event) -> Result<(), Error> {
    grow(root, &path(name), |text| {
        *log = held(text, name)?;
        log.add(&rules::moment(), event)
            .map_err(|broken| Error::Refused(broken.to_string()))
    })
}

/// Adds `event`, what a phase of `judged` came to, once `check` holds of the record as it
/// is under its lock. A note that another `ignibyte wf` wrote meanwhile is kept.
///
/// # Errors
///
/// [`Error::Refused`] when the run went on without it, and what `check` and [`add`]
/// return. Nothing is then written.
pub(super) fn settle(
    root: &Path,
    name: &str,
    judged: &Log,
    event: Event,
    check: impl FnOnce(&Log) -> Result<(), Error>,
) -> Result<(), Error> {
    grow(root, &path(name), |text| {
        let mut log = held(text, name)?;
        same(judged, &log)?;
        check(&log)?;
        log.add(&rules::moment(), event)
            .map_err(|broken| Error::Refused(broken.to_string()))
    })
}

/// Does `act` while the record of the run `name` is locked and stands as `judged` does.
/// What stands beside a record is written in here alone, so that locks are taken in one
/// order: the record's, then the other file's. `act` asks for no record.
///
/// # Errors
///
/// [`Error::Refused`] when the run went on, what `act` returns, and [`Error::Io`].
pub(super) fn within<T>(
    root: &Path,
    name: &str,
    judged: &Log,
    act: impl FnOnce(&Log) -> Result<T, Error>,
) -> Result<T, Error> {
    let path = path(name);
    let mut file = File::open(root.join(&path)).map_err(Error::io(format!("open {path}")))?;
    // Held until `file` is dropped.
    file.lock().map_err(Error::io(format!("lock {path}")))?;
    let log = held(&whole(&mut file, &path)?, name)?;
    same(judged, &log)?;
    act(&log)
}

/// Refuses `now`, a record read again, when its run is in another attempt or stands
/// elsewhere than in `judged`. A note moves neither.
fn same(judged: &Log, now: &Log) -> Result<(), Error> {
    if judged.attempt() == now.attempt() && judged.run() == now.run() {
        return Ok(());
    }
    Err(Error::Refused(
        "the run went on while this was worked out, so nothing of it is kept; `ignibyte wf \
         status` says where it is"
            .to_owned(),
    ))
}

/// Adds the line that `made` makes of the text of `path`, a file of [`RUNS`], to its end.
/// The file is locked while it is read and written, so no line comes between.
///
/// # Errors
///
/// What `made` returns, and [`Error::Io`] when the file cannot be locked or written.
pub(super) fn grow(
    root: &Path,
    path: &str,
    made: impl FnOnce(&str) -> Result<String, Error>,
) -> Result<(), Error> {
    use std::io::Write as _;

    fs::create_dir_all(root.join(RUNS)).map_err(Error::io(format!("create {RUNS}")))?;
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(root.join(path))
        .map_err(Error::io(format!("open {path}")))?;
    // Held until `file` is dropped, when the line is written. The record is
    // read again through it: another handle would wait on this lock.
    file.lock().map_err(Error::io(format!("lock {path}")))?;
    let line = made(&whole(&mut file, path)?)?;
    writeln!(file, "{line}").map_err(Error::io(format!("write {path}")))
}
