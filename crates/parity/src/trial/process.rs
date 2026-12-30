//! The processes the tool starts, and what the system says of one.
//!
//! A process is given an environment made from nothing. It is known by its id, its start,
//! its program and its folder; its command line and its environment are never read. The tool
//! looks at the processes it started and at their children, and never asks which there are.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::io::Write;
use std::path::Path;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Output;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use crate::error::Error;
use crate::trial::owned::Process;

/// How long to wait before looking again.
const PAUSE: Duration = Duration::from_millis(50);

/// The place of a process's state in `/proc/<pid>/stat`, after the program's name.
const STATE: usize = 0;

/// The place of its parent's id there.
const PARENT: usize = 1;

/// The place of the start there.
const START: usize = 19;

/// An environment, by the names in it.
pub type Settings = BTreeMap<String, String>;

/// What a process ends as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// It is asked to end.
    Term,
    /// It is ended.
    Kill,
}

/// A call of `program` in `folder`, whose environment is `settings` and nothing else.
#[must_use]
pub fn command(program: &Path, settings: &Settings, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .envs(settings)
        .current_dir(folder)
        .stdin(Stdio::null());
    command
}

/// What every process of a set is given: its programs, a home and a folder for passing
/// files of its own, and a zone.
#[must_use]
pub fn settings(home: &Path, passing: &Path, zone: &str) -> Settings {
    let all = [
        ("PATH", "/usr/local/bin:/usr/bin:/bin".to_owned()),
        ("HOME", home.display().to_string()),
        ("TMPDIR", passing.display().to_string()),
        ("LANG", "C.UTF-8".to_owned()),
        ("TZ", zone.to_owned()),
    ];
    all.map(|(name, value)| (name.to_owned(), value)).into()
}

/// The process `pid`, which is one the tool started or one of its children, with the `log`
/// it holds. What cannot be read of it is empty; there is none when it has ended.
#[must_use]
pub fn look(pid: u32, log: &str) -> Option<Process> {
    let folder = Path::new("/proc").join(pid.to_string());
    let read = |name: &str| {
        let path = fs::read_link(folder.join(name));
        path.map_or_else(|_| String::new(), |path| path.display().to_string())
    };
    let start = stat(pid, START)?;
    let (program, place) = (read("exe"), read("cwd"));
    // The same one before and after, so that no other's program is taken for its own.
    (stat(pid, START)? == start && !is_ended(pid)).then(|| Process {
        pid,
        start,
        program,
        folder: place,
        log: log.to_owned(),
    })
}

/// Whether the recorded process still runs. Its start is all that is read: when it is
/// another, the id is another process's by now.
#[must_use]
pub fn is_there(process: &Process) -> bool {
    stat(process.pid, START).as_ref() == Some(&process.start) && !is_ended(process.pid)
}

/// Whether the process `pid` has ended and waits for its parent to ask how.
fn is_ended(pid: u32) -> bool {
    stat(pid, STATE).is_none_or(|state| state == "Z" || state == "X")
}

/// The children of the recorded process `parent`, as Linux names them, each with its log.
/// Nothing of any other process is read.
pub(super) fn children(parent: &Process) -> Vec<Process> {
    let tasks = format!("/proc/{}/task", parent.pid);
    if !is_there(parent) {
        return Vec::new();
    }
    let mut found = Vec::new();
    let tasks = fs::read_dir(tasks).into_iter().flatten().flatten();
    for task in tasks {
        let named = fs::read_to_string(task.path().join("children")).unwrap_or_default();
        let pids = named.split_whitespace().filter_map(|pid| pid.parse().ok());
        let own = pids.filter(|pid| stat(*pid, PARENT) == Some(parent.pid.to_string()));
        found.extend(own.filter_map(|pid| look(pid, &parent.log)));
    }
    found
}

/// The processes `before` that still run and all they have started since, child by child: the
/// ones `allowed` may signal, and then the others.
///
/// # Errors
///
/// What `allowed` fails with.
pub fn sorted<E>(
    before: &[Process],
    allowed: impl Fn(&Process) -> Result<bool, E>,
) -> Result<(Vec<Process>, Vec<Process>), E> {
    let (mut known, mut watched): (Vec<Process>, Vec<Process>) = (Vec::new(), Vec::new());
    let mut open: Vec<Process> = before
        .iter()
        .filter(|one| is_there(one))
        .filter_map(|one| look(one.pid, &one.log).filter(|now| now.start == one.start))
        .collect();
    while let Some(one) = open.pop() {
        let is_same = |other: &Process| (other.pid, &other.start) == (one.pid, &one.start);
        if known.iter().chain(&watched).any(is_same) {
            continue;
        }
        open.extend(children(&one));
        if allowed(&one)? {
            known.push(one);
        } else {
            watched.push(one);
        }
    }
    Ok((known, watched))
}

/// Writes `sent` to the standard input of `child` and closes it. What it did not take is
/// told once it has ended: one that ended badly says why itself, and one that ended well
/// without it did not do what it was asked.
pub(super) fn sent(child: &mut Child, sent: &[u8]) -> io::Result<()> {
    match child.stdin.take() {
        Some(mut input) => input.write_all(sent),
        None => Err(io::Error::other("it has no standard input")),
    }
}

/// What `command` gives, once `given` went to its standard input.
///
/// # Errors
///
/// When it cannot be run, or ended well and had not taken all it was given.
pub fn output(command: &mut Command, given: Option<&[u8]>) -> io::Result<Output> {
    if given.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take();
    // Written beside the reading, so that one full pipe does not stop the other.
    let (output, written) = thread::scope(|scope| {
        let writing = scope.spawn(move || match (input.as_mut(), given) {
            (Some(input), Some(given)) => input.write_all(given),
            _ => Ok(()),
        });
        let output = child.wait_with_output();
        let written = writing.join();
        (
            output,
            written.unwrap_or_else(|_| Err(io::Error::other("its input was not written"))),
        )
    });
    let output = output?;
    if output.status.success() {
        written?;
    }
    Ok(output)
}

/// Sends `signal` to `process`, if it is still the one it was, its program and its folder
/// too. It says whether it was.
///
/// # Errors
///
/// When `kill` cannot be run.
pub fn send(process: &Process, signal: Signal) -> Result<bool, Error> {
    if !is_there(process) || look(process.pid, &process.log).as_ref() != Some(process) {
        return Ok(false);
    }
    let signal = match signal {
        Signal::Term => "-TERM",
        Signal::Kill => "-KILL",
    };
    Command::new("/usr/bin/kill")
        .arg(signal)
        .arg(process.pid.to_string())
        .env_clear()
        .stderr(Stdio::null())
        .status()
        .map_err(Error::io("run", "/usr/bin/kill"))?;
    Ok(true)
}

/// Whether `process` is gone `within` so long.
pub(super) fn is_gone(process: &Process, within: Duration) -> bool {
    until(within, || !is_there(process))
}

/// How `child` ended, or none when it still runs after `within`.
pub(super) fn ended(child: &mut Child, within: Duration) -> Result<Option<ExitStatus>, Error> {
    let end = Instant::now() + within;
    loop {
        let status = child
            .try_wait()
            .map_err(|error| Error::Failed(format!("a process cannot be waited for: {error}")))?;
        if status.is_some() || Instant::now() > end {
            return Ok(status);
        }
        thread::sleep(PAUSE);
    }
}

/// Whether `holds` within so long, asked again and again.
pub(super) fn until(within: Duration, mut holds: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + within;
    loop {
        if holds() {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        thread::sleep(PAUSE);
    }
}

/// The word at `place` of `/proc/<pid>/stat`, counted after the program's name, which may
/// hold a space or a bracket itself.
fn stat(pid: u32, place: usize) -> Option<String> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, rest) = text.rsplit_once(") ")?;
    rest.split(' ').nth(place).map(str::to_owned)
}
