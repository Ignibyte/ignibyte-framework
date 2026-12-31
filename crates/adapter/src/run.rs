//! One program started, waited for and told of.

use std::io;
use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::thread;

use ignibyte_project::Refusal;

use crate::fault::Fault;
use crate::fault::Word;
use crate::report::Effect;
use crate::report::Report;
use crate::report::Said;
use crate::report::Started;

/// The most bytes of what a program said that an answer keeps.
const TAIL: usize = 64 * 1024;

/// The most bytes of what a program said that are read.
const DOCUMENT: usize = 64 * 1024 * 1024;

/// How much is read at a time.
const PIECE: usize = 16 * 1024;

/// How a program ended.
#[derive(Debug)]
pub(crate) struct Ran {
    /// Its exit code.
    pub(crate) exit: Option<i32>,
    /// What it answered: its standard output, or both of its streams in their order.
    pub(crate) text: String,
}

impl Ran {
    /// Whether it ended well.
    pub(crate) fn is_good(&self) -> bool {
        self.exit == Some(0)
    }
}

/// The last bytes of a stream, `most` of them at the most.
struct Kept {
    most: usize,
    bytes: Vec<u8>,
    all: u64,
}

impl Kept {
    /// Reads `from` to its end, and hands it on to the error stream when it `is_told`.
    fn read(mut from: impl Read, most: usize, is_told: bool) -> io::Result<Self> {
        let mut kept = Self {
            most,
            bytes: Vec::new(),
            all: 0,
        };
        let mut piece = vec![0; PIECE];
        loop {
            let read = match from.read(&mut piece) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            let new = piece.get(..read).unwrap_or_default();
            kept.all += u64::try_from(read).unwrap_or(u64::MAX);
            kept.bytes.extend_from_slice(new);
            // Twice as much is held at the most, so that little is moved.
            if kept.bytes.len() > kept.most.saturating_mul(2) {
                kept.cut();
            }
            if is_told {
                // The program goes on when nobody listens any more.
                let _ = io::stderr().write_all(new);
            }
        }
        kept.cut();
        Ok(kept)
    }

    /// Drops all but the last bytes.
    fn cut(&mut self) {
        let over = self.bytes.len().saturating_sub(self.most);
        self.bytes.drain(..over);
    }

    /// Its text.
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// Its last bytes, for an answer.
    fn said(&self) -> Said {
        let over = self.bytes.len().saturating_sub(TAIL);
        let last = self.bytes.get(over..).unwrap_or_default();
        Said {
            bytes: self.all,
            tail: String::from_utf8_lossy(last).into_owned(),
        }
    }
}

/// The program that `command` starts, as an answer tells it once it is over.
fn started(name: &str, sha256: Option<&str>, command: &Command) -> Started {
    let arguments = command.get_args();
    Started {
        name: name.to_owned(),
        path: PathBuf::from(command.get_program()),
        sha256: sha256.map(str::to_owned),
        arguments: arguments
            .map(|one| one.to_string_lossy().into_owned())
            .collect(),
        exit: None,
        said: Said::default(),
    }
}

/// The fault of the program at `path`, whose words could not be read or waited for.
fn lost(path: &Path) -> impl Fn(io::Error) -> Fault {
    let path = path.to_owned();
    move |error| {
        Fault::new(
            Word::Failed,
            format!("{} was started, and then lost: {error}", path.display()),
        )
    }
}

/// Runs `command`, the program `name`, to its end. Both of its streams are one, in their order,
/// and are handed on as they come. `effect` is what may have come about once it has begun.
///
/// # Errors
///
/// `unreadable` when it was not started, and `failed` when it was and could not be followed. How
/// it ended is the caller's to judge.
pub(crate) fn whole(
    report: &mut Report,
    name: &str,
    sha256: Option<&str>,
    mut command: Command,
    effect: Effect,
) -> Result<Ran, Fault> {
    let mut one = started(name, sha256, &command);
    let refused = |error| Refusal::io("start", &one.path)(error);
    let (from, to) = io::pipe().map_err(refused)?;
    let beside = to.try_clone().map_err(refused)?;
    command.stdin(Stdio::null()).stdout(to).stderr(beside);
    // A group of its own: a signal to this program does not end a cargo half way.
    let mut child = command.process_group(0).spawn().map_err(refused)?;
    // Its ends of the pipe are the child's alone now, or it would never end.
    drop(command);
    report.raise(effect);
    let kept = Kept::read(from, DOCUMENT, /* is_told */ true);
    let ended = child.wait();
    let at = one.path.clone();
    if let Ok(status) = &ended {
        one.exit = status.code();
    }
    if let Ok(kept) = &kept {
        one.said = kept.said();
    }
    let exit = one.exit;
    report.start(one);
    ended.map_err(lost(&at))?;
    let kept = kept.map_err(lost(&at))?;
    Ok(Ran {
        exit,
        text: kept.text(),
    })
}

/// Runs `command`, the program `name`, as [`whole`] does, but for its standard output: that is a
/// document, is read whole, and is not handed on.
///
/// # Errors
///
/// As [`whole`], and `failed` when the document is larger than any is.
pub(crate) fn document(
    report: &mut Report,
    name: &str,
    sha256: Option<&str>,
    mut command: Command,
    effect: Effect,
) -> Result<Ran, Fault> {
    let mut one = started(name, sha256, &command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = command
        .spawn()
        .map_err(|error| Refusal::io("start", &one.path)(error))?;
    report.raise(effect);
    let (out, error) = (child.stdout.take(), child.stderr.take());
    let (answer, said) = thread::scope(|scope| {
        let said =
            scope.spawn(|| error.map(|from| Kept::read(from, TAIL, /* is_told */ true)));
        let answer = out.map(|from| Kept::read(from, DOCUMENT, /* is_told */ false));
        (answer, said.join().ok().flatten())
    });
    let ended = child.wait();
    let at = one.path.clone();
    if let Ok(status) = &ended {
        one.exit = status.code();
    }
    if let Some(Ok(said)) = &said {
        one.said = said.said();
    }
    let exit = one.exit;
    report.start(one);
    ended.map_err(lost(&at))?;
    let gone = || io::Error::other("its streams were not read");
    said.ok_or_else(gone)
        .and_then(|said| said)
        .map_err(lost(&at))?;
    let answer = answer
        .ok_or_else(gone)
        .and_then(|answer| answer)
        .map_err(lost(&at))?;
    if answer.all > u64::try_from(answer.bytes.len()).unwrap_or(u64::MAX) {
        return Err(Fault::new(
            Word::Failed,
            format!(
                "{} answered with {} bytes, more than is read",
                at.display(),
                answer.all
            ),
        ));
    }
    Ok(Ran {
        exit,
        text: answer.text(),
    })
}
