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
    let path = path(name);
    let text = match File::open(root.join(&path)) {
        // Read under a shared lock, so no line is read half written.
        Ok(mut file) => {
            file.lock_shared()
                .map_err(Error::io(format!("lock {path}")))?;
            whole(&mut file, &path)?
        }
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Error::io(format!("read {path}"))(error)),
    };
    held(&text, name)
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
    use std::io::Write as _;

    let path = path(name);
    fs::create_dir_all(root.join(RUNS)).map_err(Error::io(format!("create {RUNS}")))?;
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(root.join(&path))
        .map_err(Error::io(format!("open {path}")))?;
    // Held until `file` is dropped, when the line is written. The record is
    // read again through it: another handle would wait on this lock.
    file.lock().map_err(Error::io(format!("lock {path}")))?;
    *log = held(&whole(&mut file, &path)?, name)?;
    let line = log
        .add(&rules::moment(), event)
        .map_err(|broken| Error::Refused(broken.to_string()))?;
    writeln!(file, "{line}").map_err(Error::io(format!("write {path}")))
}
