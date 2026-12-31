//! One request to an engine's adapter, and its answer.

use std::env;
use std::io::Read;
use std::io::Write;
use std::path::PathBuf;
use std::process;
use std::process::Command;
use std::process::Stdio;

use ignibyte_adapter::HANDED;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use serde::Deserialize;
use serde_json::Map;
use serde_json::Value;

use crate::engines::Adapter;
use crate::fault::Fault;
use crate::fault::Word;

/// The most bytes of an answer.
const MOST: u64 = 256 * 1024 * 1024;

/// The exit code of what was begun and not done.
const FAILED: u8 = 1;

/// Why it was not done.
#[derive(Debug, Deserialize)]
pub(crate) struct Reason {
    /// One word.
    pub(crate) word: String,
    /// What is wrong, and what to do.
    pub(crate) says: String,
}

/// The project that an answer is of, whole, as `PROTOCOL.md` has it.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Identity {
    /// Its folder.
    pub(crate) root: PathBuf,
    /// Its id.
    id: String,
    /// Its engine.
    engine: String,
    /// The commit of its release.
    revision: String,
    /// The SHA-256 of its release's document.
    document: String,
    /// The SHA-256 of its own file.
    file: String,
}

impl Identity {
    /// Who `reading` is of.
    pub(crate) fn of(reading: &Reading) -> Self {
        Self {
            root: reading.root.clone(),
            id: reading.id.clone(),
            engine: reading.engine.clone(),
            revision: reading.revision.clone(),
            document: reading.document.clone(),
            file: reading.file.clone(),
        }
    }
}

/// An `ignibyte.response/1`, as far as this command reads it.
#[derive(Debug, Deserialize)]
pub(crate) struct Answer {
    schema: String,
    id: Option<String>,
    operation: Option<String>,
    /// Whether it was done.
    pub(crate) ok: bool,
    /// Why not.
    pub(crate) error: Option<Reason>,
    /// What may have been written: `none`, `read` or `written`.
    effect: String,
    /// The project, once it was proven.
    pub(crate) project: Option<Identity>,
    /// What was found or made.
    #[serde(default)]
    pub(crate) result: Value,
    /// What is wrong in the project.
    #[serde(default)]
    pub(crate) diagnostics: Vec<Value>,
    /// The answer as it came.
    #[serde(skip)]
    pub(crate) text: String,
}

impl Answer {
    /// The code that the adapter ends with by its own answer.
    pub(crate) fn exit(&self) -> u8 {
        match (self.ok, self.effect.as_str()) {
            (true, _) => 0,
            (false, "none") => 2,
            (false, _) => FAILED,
        }
    }

    /// Why it was not done, if it was not.
    pub(crate) fn fault(&self) -> Option<Fault> {
        if self.ok {
            return None;
        }
        let (word, says) = self.error.as_ref().map_or_else(
            || ("failed", "the adapter says no more"),
            |error| (error.word.as_str(), error.says.as_str()),
        );
        Some(Fault::told(word, says, self.exit()))
    }
}

/// What is known when an adapter gave no answer: that something may have been written.
fn unanswered(adapter: &Adapter, why: impl std::fmt::Display) -> Fault {
    Fault::told(
        Word::Failed.as_str(),
        format!(
            "{} gave no answer: {why}; look at what it may have written",
            adapter.program.display()
        ),
        FAILED,
    )
}

/// Asks `adapter` to do `operation` with `fields`, and gives its answer, done or not. What the
/// adapter says on the way goes to the error stream, but for `discover`, whose answer has it all.
/// It is given `PATH` and what the protocol
/// hands on, and nothing else of the environment.
///
/// # Errors
///
/// `unreadable` when it cannot be started, and `failed` when it gave no answer to this request.
pub(crate) fn ask(
    adapter: &Adapter,
    operation: &str,
    fields: Map<String, Value>,
) -> Result<Answer, Fault> {
    let id = format!("ignibyte-{}", process::id());
    let mut request = fields;
    for (name, value) in [
        ("schema", "ignibyte.request/1"),
        ("id", &id),
        ("operation", operation),
    ] {
        request.insert(name.to_owned(), value.into());
    }
    let handed = HANDED.iter().chain(&["PATH"]);
    let mut child = Command::new(&adapter.program)
        .args(&adapter.words)
        .arg(&adapter.prefix)
        .env_clear()
        .envs(handed.filter_map(|name| Some((name, env::var_os(name)?))))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if operation == "discover" {
            Stdio::null()
        } else {
            Stdio::inherit()
        })
        .spawn()
        .map_err(Refusal::io("start", &adapter.program))?;
    if let Some(mut input) = child.stdin.take() {
        // One that does not read its request has no answer, which is told below.
        let _ = input.write_all(Value::Object(request).to_string().as_bytes());
    }
    let mut text = String::new();
    let read = child
        .stdout
        .take()
        .map_or(Ok(0), |output| output.take(MOST).read_to_string(&mut text));
    let status = child.wait().map_err(|error| unanswered(adapter, error))?;
    read.map_err(|error| unanswered(adapter, error))?;
    let mut answer: Answer =
        serde_json::from_str(&text).map_err(|error| unanswered(adapter, error))?;
    let is_its = answer.schema == "ignibyte.response/1"
        && answer.id.as_ref() == Some(&id)
        && answer.operation.as_deref() == Some(operation)
        && ["none", "read", "written"].contains(&answer.effect.as_str());
    if !is_its {
        return Err(unanswered(adapter, "what it said is of another request"));
    }
    if status.code() != Some(i32::from(answer.exit())) {
        return Err(unanswered(
            adapter,
            format!("it ended with {status}, and its answer says otherwise"),
        ));
    }
    answer.text = text;
    Ok(answer)
}
