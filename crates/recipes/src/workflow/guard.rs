//! `ignibyte wf guard`: the hook of both clients. It reads what the client
//! is about to do and refuses what the run does not allow, before it is
//! done.
//!
//! Claude Code and Codex send the same fields: the tool's name, its input
//! and the folder it works in. Both take exit 2 as a refusal and show the
//! agent what is on stderr; any other failure lets the call through, so
//! every fault here is a refusal.

use std::io::Read as _;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

use rustal_wf::Area;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standing;
use serde::Deserialize;
use serde_json::Value;

use crate::error::Error;
use crate::specs;
use crate::workflow::calls;
use crate::workflow::git;
use crate::workflow::store;

/// The lines of Codex's patch that name a file it writes.
const PATCHED: [&str; 4] = [
    "*** Add File: ",
    "*** Update File: ",
    "*** Delete File: ",
    "*** Move to: ",
];

/// What a client sends its hook, as far as the guard reads it.
#[derive(Debug, Deserialize)]
struct Payload {
    /// The tool: `Write`, `Edit`, `NotebookEdit`, `Bash` or `apply_patch`.
    tool_name: String,
    /// Its input.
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
    let payload: Payload = serde_json::from_str(text)
        .map_err(|error| Error::Blocked(format!("the hook's payload is not one: {error}")))?;
    let given = |key: &str| payload.tool_input.get(key).and_then(Value::as_str);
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
    if area == Area::Prose {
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
    Ok(None)
}

/// Judges the calls of git in `command`, run in the folder `cwd`.
fn shell(root: &Path, cwd: &Path, command: &str) -> Result<(), Error> {
    let home = whole(root)?;
    for call in calls::git(command) {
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
    let tree = git::tree(root)?;
    if git::tree_of(root, &head)? == tree {
        return Ok(());
    }
    let made = store::all(root)?.iter().any(|run| {
        run.standing() == Standing::Completed
            && run.base() == head
            && run.tree() == Some(tree.as_str())
    });
    if made {
        Ok(())
    } else {
        Err(Error::Blocked(
            "the app differs from its last commit, and no completed run made it what it is; \
             work the change with `ignibyte wf start <name>`"
                .to_owned(),
        ))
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
