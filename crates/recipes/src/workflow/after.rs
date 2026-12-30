//! `ignibyte wf after`: the hook of both clients once a call is over, and when a
//! session begins. It tells the agent which pages of `docs/` are owed for what
//! changed, while it still has the change in mind.
//!
//! It is also told of a session's other moments, from which `knowledge` finds which
//! page of the app's sources came back to whom, and in Codex it hands that page over.
//!
//! Of what is owed it reads the app and never the call: an edit, a patch, a command,
//! what a command generated and what ended in the background since are one to it.
//! It refuses nothing, for what was done is done. It answers exit 0 with
//! `additionalContext`, which both clients give the agent beside what the tool
//! said. A reason of exit 2, or `decision: block`, takes the place of that in
//! Codex.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read as _;
use std::path::Path;
use std::path::PathBuf;

use rustal_wf::digest;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::json;

use crate::engine;
use crate::error::Error;
use crate::explain;
use crate::explain::Depth;
use crate::explain::Owed;
use crate::knowledge;
use crate::knowledge::Heard;
use crate::workflow::git;
use crate::workflow::wall;

/// The event a session sends as it begins, or goes on.
const START: &str = "SessionStart";

/// The events whose hook may tell the agent something. Of the others, which say when a
/// model was asked, a child began or a context was cut, it hears alone.
const TELLING: [&str; 3] = ["PostToolUse", "PostToolUseFailure", START];

/// The folder, in git's, of what each session was told.
const TOLD: &str = "told";

/// How many things are told at once. Codex shows an agent about 2500 tokens of
/// a hook's answer.
const MOST: usize = 10;

/// What a client sends its hook, as far as this reads it.
#[derive(Debug, Deserialize)]
struct Payload {
    /// The event: `PostToolUse`, `PostToolUseFailure` or `SessionStart`.
    hook_event_name: String,
    /// The session.
    #[serde(default)]
    session_id: String,
}

/// What a session was told. Losing it costs a second telling and no more.
#[derive(Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
struct Told {
    /// The last commit it saw.
    head: Option<String>,
    /// What is owed that it knows of, by [`Owed::key`].
    keys: BTreeSet<String>,
}

/// Answers the call on stdin for the app at `root`: nothing when there is
/// nothing new to tell.
///
/// # Errors
///
/// [`Error::Refused`] when the payload is none. A fault met later is told to the
/// agent.
pub(crate) fn after(root: &Path) -> Result<Vec<String>, Error> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(Error::io("read the hook's payload"))?;
    let fault = |error| Error::Refused(format!("the hook's payload is not one: {error}"));
    let whole: Value = serde_json::from_str(&text).map_err(fault)?;
    let heard = knowledge::after(root, &whole);
    let event = whole.get("hook_event_name").and_then(Value::as_str);
    if event.is_some_and(|event| !TELLING.contains(&event)) {
        return heard.map(|_| Vec::new());
    }
    let payload = Payload::deserialize(&whole).map_err(fault)?;
    let heard = heard.unwrap_or_else(|error| Heard {
        page: None,
        notices: vec![format!("what came back cannot be told: {error}")],
    });
    // A page is handed over alone: with more beside it, it may not fit.
    let said =
        heard.page.or_else(|| {
            let mut notices = heard.notices;
            notices.extend(told(root, &payload).unwrap_or_else(|error| {
                Some(format!("the pages of `docs/` cannot be held: {error}"))
            }));
            (!notices.is_empty()).then(|| notices.join("\n\n"))
        });
    Ok(said
        .map(|said| {
            json!({
                "hookSpecificOutput": {
                    "hookEventName": payload.hook_event_name,
                    "additionalContext": said,
                }
            })
            .to_string()
        })
        .into_iter()
        .collect())
}

/// What the agent is told; none when it knows all there is.
fn told(root: &Path, payload: &Payload) -> Result<Option<String>, Error> {
    let file = file(root, &payload.session_id)?;
    // What does not read is told again.
    let before: Told = engine::read(&file)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let owed = explain::verdict(root, Depth::Quick)?.owed;
    let new: Vec<&Owed> = owed
        .iter()
        .filter(|one| payload.hook_event_name == START || !before.keys.contains(&one.key()))
        .collect();
    let mut said = Vec::new();
    if !new.is_empty() {
        said.push(owing(&new, owed.len()));
    }
    let head = git::commit(root)?;
    if let (Some(head), Some(seen)) = (&head, &before.head)
        && head != seen
        && git::parent(root, head)?.as_ref() == Some(seen)
        && let Err(error) = wall::wall(root, head, None)
    {
        said.push(format!(
            "the commit just made does not hold, and `ignibyte wf wall` refuses it: {error}"
        ));
    }
    let now = Told {
        head,
        keys: owed.iter().map(Owed::key).collect(),
    };
    if now != before {
        keep(&file, &now)?;
    }
    Ok((!said.is_empty()).then(|| said.join("\n\n")))
}

/// Says `new`, of the `count` things that are owed.
fn owing(new: &[&Owed], count: usize) -> String {
    let mut out = vec!["The pages of `docs/` are owed an update for what changed:".to_owned()];
    for one in new.iter().take(MOST) {
        out.extend(one.lines().map(|line| format!("  {line}")));
    }
    let more = count.saturating_sub(new.len().min(MOST));
    if more > 0 {
        out.push(format!(
            "  and {more} more, which `ignibyte wiki check` lists"
        ));
    }
    out.push(
        "This is part of the change: once the code is settled and formatted, read each file again \
         and mend each section. A new hash, a new layout or a note is no update, and `ignibyte wf \
         pass` waits for this."
            .to_owned(),
    );
    out.join("\n")
}

/// The file of what the session `session` was told.
fn file(root: &Path, session: &str) -> Result<PathBuf, Error> {
    let name = digest(session).replace(':', "-");
    Ok(git::scratch(root)?.join(TOLD).join(format!("{name}.json")))
}

/// Writes `told` to `file`, whole: another call of the session may read it now.
fn keep(file: &Path, told: &Told) -> Result<(), Error> {
    let fault = || format!("write {}", file.display());
    let text = serde_json::to_string(told)
        .map_err(|error| Error::Recipe(format!("what a session was told: {error}")))?;
    let beside = file.with_extension(format!("{}.new", std::process::id()));
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(Error::io(fault()))?;
    }
    fs::write(&beside, text).map_err(Error::io(fault()))?;
    fs::rename(&beside, file).map_err(Error::io(fault()))
}
