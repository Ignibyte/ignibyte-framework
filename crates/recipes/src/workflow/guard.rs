//! `ignibyte wf guard`: the hook of both clients. It reads what the client
//! is about to do and refuses what the run does not allow, before it is
//! done.
//!
//! Claude Code and Codex send the same fields: the tool's name, its input
//! and the folder it works in. Both take exit 2 as a refusal and show the
//! agent what is on stderr; any other failure lets the call through, so
//! every fault here is a refusal.
//!
//! What a call did is told after it, by [`after`](mod@super::after).

use std::io::Read as _;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

use rustal_wf::Area;
use rustal_wf::Counting;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standing;
use serde::Deserialize;
use serde_json::Value;

use crate::error::Error;
use crate::explain;
use crate::knowledge;
use crate::specs;
use crate::workflow::calls;
use crate::workflow::git;
use crate::workflow::store;
use crate::workflow::wall;

/// The lines of Codex's patch that name a file it writes.
const PATCHED: [&str; 4] = [
    "*** Add File: ",
    "*** Update File: ",
    "*** Delete File: ",
    "*** Move to: ",
];

/// The folders of a plan, which wait for what it rests on.
const PLANNED: [&str; 2] = ["product/", "specs/"];

/// What a client sends its hook, as far as the guard reads it.
#[derive(Debug, Deserialize)]
struct Payload {
    /// The tool: `Write`, `Edit`, `NotebookEdit`, `Bash` or `apply_patch`.
    tool_name: String,
    /// Its input; none of a tool that takes none.
    #[serde(default)]
    tool_input: Value,
    /// The folder the client works in.
    cwd: PathBuf,
}

/// Judges the call on stdin for the app at `root`. It answers no line: a
/// client shows what a hook prints.
///
/// # Errors
///
/// [`Error::Blocked`] with the reason, for a call the run does not allow and
/// for one that cannot be judged.
pub(crate) fn guard(root: &Path) -> Result<Vec<String>, Error> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| Error::Blocked(format!("the hook's payload cannot be read: {error}")))?;
    match judged(root, &text) {
        Ok(()) => Ok(Vec::new()),
        Err(Error::Blocked(reason)) => Err(Error::Blocked(reason)),
        Err(error) => Err(Error::Blocked(format!("this cannot be judged: {error}"))),
    }
}

/// Judges the call `text` tells.
fn judged(root: &Path, text: &str) -> Result<(), Error> {
    let fault = |error| Error::Blocked(format!("the hook's payload is not one: {error}"));
    let told: Value = serde_json::from_str(text).map_err(fault)?;
    let payload = Payload::deserialize(&told).map_err(fault)?;
    heard(&payload, knowledge::before(root, &told))?;
    let outcome = allowed(root, &payload);
    if outcome.is_err() {
        // Nothing waits for the end of a call that is not made.
        heard(&payload, knowledge::refused(root, &told))?;
    }
    outcome
}

/// What was made of a call as it was heard. What cannot be kept of a call holds one that
/// reads, and no other: a plan whose drafts were not seen is held at its pass.
fn heard(payload: &Payload, outcome: Result<(), Error>) -> Result<(), Error> {
    let is_read = payload.tool_input.to_string().contains("wf read");
    match outcome {
        Err(error) if is_read || matches!(error, Error::Blocked(_)) => Err(error),
        _ => Ok(()),
    }
}

/// Judges the call of `payload`.
fn allowed(root: &Path, payload: &Payload) -> Result<(), Error> {
    let given = |key: &str| payload.tool_input.get(key).and_then(Value::as_str);
    // What the pages say now is kept before anything changes. A record that
    // cannot be read is told by what asks for it below.
    if matches!(
        payload.tool_name.as_str(),
        "Write" | "Edit" | "NotebookEdit" | "apply_patch" | "Bash"
    ) {
        let _ = explain::observe(root);
    }
    let missing = |key: &str| {
        Error::Blocked(format!(
            "the call of `{}` names no `{key}`",
            payload.tool_name
        ))
    };
    match payload.tool_name.as_str() {
        "Write" | "Edit" | "NotebookEdit" => {
            let path = given("file_path")
                .or_else(|| given("notebook_path"))
                .ok_or_else(|| missing("file_path"))?;
            write(root, &payload.cwd, &[path])
        }
        "apply_patch" => {
            let patch = given("command").ok_or_else(|| missing("command"))?;
            let paths: Vec<&str> = patch
                .lines()
                .filter_map(|line| {
                    PATCHED
                        .iter()
                        .find_map(|mark| line.trim_start().strip_prefix(mark))
                })
                .map(str::trim)
                .collect();
            if paths.is_empty() {
                return Err(Error::Blocked("the patch names no file".to_owned()));
            }
            write(root, &payload.cwd, &paths)
        }
        "Bash" => {
            let command = given("command").ok_or_else(|| missing("command"))?;
            shell(root, &payload.cwd, command)
        }
        _ => Ok(()),
    }
}

/// Judges a write of `paths`, each as the client has it in the folder `cwd`.
fn write(root: &Path, cwd: &Path, paths: &[&str]) -> Result<(), Error> {
    let home = whole(root)?;
    let open = store::open(root)?.map(|(run, _)| run);
    for path in paths {
        let path = whole(&cwd.join(path))?;
        // A file outside the app is no part of its run.
        let Ok(path) = path.strip_prefix(&home) else {
            continue;
        };
        let path = path.to_string_lossy().replace('\\', "/");
        if let Some(reason) = refused(root, open.as_ref(), &path)? {
            return Err(Error::Blocked(reason));
        }
    }
    Ok(())
}

/// Why the app's file `path` may not be written now; none when it may.
fn refused(root: &Path, open: Option<&Run>, path: &str) -> Result<Option<String>, Error> {
    let area = Area::of(path);
    if matches!(area, Area::Prose | Area::Draft) {
        return Ok(None);
    }
    if area == Area::Record {
        return Ok(Some(format!(
            "`{path}` is a run's record, which `ignibyte wf` alone writes"
        )));
    }
    let at = open.and_then(|run| match run.standing() {
        Standing::At(phase) => Some((run, phase)),
        Standing::Completed | Standing::Abandoned => None,
    });
    let Some((run, phase)) = at else {
        return Ok(Some(format!(
            "no run is open, so `{path}` may not change; `ignibyte wf start <name>` begins one"
        )));
    };
    if !area.written_at(phase) {
        let way = match (area, phase) {
            (Area::Promise, _) => {
                "a spec changes at `plan`: `ignibyte wf reopen plan --because <why>`"
            }
            (_, Phase::Plan) => "write the spec first: `ignibyte wf pass` then opens `code`",
            _ => "the app changes at `code`: `ignibyte wf reopen code --because <why>`",
        };
        return Ok(Some(format!(
            "the run `{}` is at `{phase}`, where `{path}` may not change; {way}",
            run.name()
        )));
    }
    if area == Area::Ruler && !specs::measures(root, run.name(), path)? {
        return Ok(Some(format!(
            "`{path}` measures the change, and the spec `{}` does not name it in `rulers`; a spec \
             changes at `plan`",
            run.name()
        )));
    }
    if phase == Phase::Plan && PLANNED.iter().any(|folder| path.starts_with(folder)) {
        return waits(root, run, path);
    }
    Ok(None)
}

/// Why the file `path` of the plan may not be drafted yet; none when what `run` rests
/// on came back, and for a draft that is there.
fn waits(root: &Path, run: &Run, path: &str) -> Result<Option<String>, Error> {
    let reason = knowledge::waits(root, None)?;
    if reason.is_some()
        && git::changed(root, run.base())?
            .iter()
            .any(|one| one == path)
    {
        return Ok(None);
    }
    Ok(reason.map(|reason| format!("`{path}` waits: {reason}")))
}

/// Judges the calls of git in `command`, run in the folder `cwd`.
fn shell(root: &Path, cwd: &Path, command: &str) -> Result<(), Error> {
    if calls::decides(command) {
        return Err(Error::Blocked(
            "a review is decided by somebody who did not make the change, and never by the agent: \
             give whoever looks the lines that `ignibyte wf review ask` printed"
                .to_owned(),
        ));
    }
    let home = whole(root)?;
    let calls = calls::git(command);
    for (at, call) in calls.iter().enumerate() {
        if call.verb != "commit" {
            continue;
        }
        let place = match &call.folder {
            Some(folder) => whole(&cwd.join(folder))?,
            None => home.clone(),
        };
        // Another repository's commit is not the app's.
        if place.starts_with(&home) {
            delivered(root)?;
            let before = calls.get(..at).unwrap_or_default();
            proposed(root, calls::unsure(command, before, call))?;
        }
    }
    Ok(())
}

/// Holds the app as it is to a completed run, when it differs from HEAD.
fn delivered(root: &Path) -> Result<(), Error> {
    if let Some((run, _)) = store::open(root)? {
        return Err(Error::Blocked(format!(
            "the run `{}` is open; its change is committed once `ignibyte wf pass` completes it",
            run.name()
        )));
    }
    // An app's first commit is of no change.
    let Some(head) = git::commit(root)? else {
        return Ok(());
    };
    let tree = git::listing(root)?;
    let was = git::listing_of(root, &head)?;
    if was.digest(Counting::Now) == tree.digest(Counting::Now) {
        return Ok(());
    }
    if wall::made(root, root, &head, &tree)?.is_some() {
        Ok(())
    } else {
        Err(Error::Blocked(
            "the app differs from its last commit, and no completed run made it what it is; \
             work the change with `ignibyte wf start <name>`"
                .to_owned(),
        ))
    }
}

/// Holds the commit git would make of what is staged, its record, its spec, its
/// pages and its files together, as the wall holds one that was made. `unsure`
/// says why it cannot be told from what is staged.
fn proposed(root: &Path, unsure: Option<String>) -> Result<(), Error> {
    // An app's first commit is of no change.
    let Some(head) = git::commit(root)? else {
        return Ok(());
    };
    if let Some(reason) = unsure {
        return Err(Error::Blocked(format!(
            "what this would commit cannot be told before it runs: {reason}. Stage in a command of \
             its own (`git add -A`, or each path), then `git commit -m <message>` in the next, \
             which commits what is staged and nothing else"
        )));
    }
    let tree = git::staged(root)?;
    match wall::proposed(root, &tree, &head) {
        Err(Error::Refused(reason)) => Err(Error::Blocked(format!(
            "what is staged does not hold as a commit: {reason}"
        ))),
        other => other,
    }
}

/// `path` from the root of the disk, with its links followed as far as it
/// exists.
fn whole(path: &Path) -> Result<PathBuf, Error> {
    let path = std::path::absolute(path).map_err(Error::io(format!("find {}", path.display())))?;
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            _ => plain.push(part),
        }
        // A link is followed where it is met, so `..` leaves what it names.
        if let Ok(real) = plain.canonicalize() {
            plain = real;
        }
    }
    Ok(plain)
}
