//! One request to an engine's adapter, and its answer.

use std::env;
use std::fmt::Display;
use std::io::Read;
use std::io::Write;
use std::path::PathBuf;
use std::process;
use std::process::Command;
use std::process::Stdio;

use ignibyte_adapter::HANDED;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::objects;
use serde::Deserialize;
use serde::Deserializer;
use serde::de::DeserializeOwned;
use serde::de::Error;
use serde_json::Map;
use serde_json::Value;

use crate::engines::Adapter;
use crate::fault::Fault;
use crate::fault::Word;
use crate::ledger::Line;
use crate::ledger::core;
use crate::ledger::core::Ended;
use crate::ledger::core::Programs;

/// The schema of an answer.
const SCHEMA: &str = "ignibyte.response/1";

/// The most bytes of an answer.
const MOST: u64 = 256 * 1024 * 1024;

/// The exit code of what was begun and not done.
const FAILED: u8 = 1;

/// A field that is always there, if only as `null`. An object is one, and no list of its values.
fn told<'de, D: Deserializer<'de>, T: DeserializeOwned>(from: D) -> Result<Option<T>, D::Error> {
    let its = Option::<Map<String, Value>>::deserialize(from)?;
    its.map(|its| T::deserialize(Value::Object(its)).map_err(D::Error::custom))
        .transpose()
}

/// A field that is always there, if only as `null`.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(from)
}

/// Why it was not done.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reason {
    /// One word.
    pub(crate) word: String,
    /// What is wrong, and what to do.
    pub(crate) says: String,
}

/// What a program said.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    bytes: u64,
    tail: String,
}

/// A program that the adapter started.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Started {
    name: String,
    path: PathBuf,
    /// Of a program of the release alone.
    sha256: Option<String>,
    #[serde(rename = "arguments")]
    _arguments: Vec<String>,
    /// `null` when a signal ended it.
    #[serde(deserialize_with = "present")]
    exit: Option<i64>,
    #[serde(deserialize_with = "told")]
    said: Option<Said>,
}

/// The project that an answer is of, whole, as `PROTOCOL.md` has it.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Identity {
    /// Its folder.
    pub(crate) root: PathBuf,
    /// Its id.
    pub(crate) id: String,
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

/// An `ignibyte.response/1`. Each of its fields is always there, and there is no other.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answer {
    schema: String,
    #[serde(deserialize_with = "present")]
    id: Option<String>,
    #[serde(deserialize_with = "present")]
    operation: Option<String>,
    /// The programs that were started.
    #[serde(deserialize_with = "objects")]
    started: Vec<Started>,
    /// Whether it was done.
    pub(crate) ok: bool,
    /// Why not.
    #[serde(deserialize_with = "told")]
    pub(crate) error: Option<Reason>,
    /// What may have been written: `none`, `read` or `written`.
    effect: String,
    /// The project, once it was proven.
    #[serde(deserialize_with = "told")]
    pub(crate) project: Option<Identity>,
    /// What was found or made.
    pub(crate) result: Value,
    /// What is wrong in the project.
    pub(crate) diagnostics: Vec<Value>,
    /// The answer as it came.
    #[serde(skip)]
    pub(crate) text: String,
}

impl Started {
    /// Whether what it said is no longer than what was kept of it.
    fn is_whole(&self) -> bool {
        self.said.as_ref().is_some_and(|said| {
            // A letter that was cut is told by one of three bytes.
            said.bytes > 0 || said.tail.is_empty()
        })
    }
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

    /// Why it is no answer that there can be, if it is none: its parts deny each other.
    fn wrong(&self) -> Option<&'static str> {
        let of_release = self.started.iter().any(|one| one.sha256.is_some());
        let is_named = self
            .started
            .iter()
            .all(|one| !one.name.is_empty() && one.path.is_absolute() && one.is_whole());
        if self.schema != SCHEMA {
            Some("it is no `ignibyte.response/1`")
        } else if !["none", "read", "written"].contains(&self.effect.as_str()) {
            Some("its `effect` is none that there is")
        } else if self.ok != self.error.is_none() {
            Some("its `ok` and its `error` deny each other")
        } else if self.error.as_ref().is_some_and(|why| why.word.is_empty()) {
            Some("its `error` has no word")
        } else if self.effect == "none" && of_release {
            Some("it says that nothing was started, and names a program of the release")
        } else if !is_named {
            Some("it names a program without its name, its whole path or what it said")
        } else if !self.diagnostics.iter().all(Value::is_object) {
            Some("its `diagnostics` are no objects")
        } else {
            None
        }
    }

    /// What is known by it once it was held to its request and its project, for `operation`.
    pub(crate) fn ended(&self, operation: &str) -> Ended {
        // A shell tells of a signal by a code above this one.
        let is_ended = |one: &Started| one.exit.is_some_and(|code| (0..=128).contains(&code));
        let is_unrecorded = self
            .error
            .as_ref()
            .is_some_and(|why| why.word == ignibyte_adapter::Word::UnrecordedAfter.as_str());
        Ended {
            said: Some(match self.effect.as_str() {
                _ if self.ok => core::Said::Done,
                "none" => core::Said::Untouched,
                "written" if operation == "create" => core::Said::Half,
                _ if is_unrecorded => core::Said::Half,
                _ => core::Said::Failed,
            }),
            programs: if self.started.is_empty() {
                Programs::Unnamed
            } else if self.started.iter().all(is_ended) {
                Programs::Ended
            } else {
                Programs::Cut
            },
        }
    }

    /// Reads the answer `text`, whole and agreeing with itself.
    ///
    /// # Errors
    ///
    /// Why it is none.
    pub(crate) fn kept(text: &str) -> Result<Self, String> {
        // By itself serde takes a list of the values for an object too.
        if !text.trim_start().starts_with('{') {
            return Err("it is no JSON object".to_owned());
        }
        let mut answer: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if let Some(why) = answer.wrong() {
            return Err(why.to_owned());
        }
        text.clone_into(&mut answer.text);
        Ok(answer)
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

/// That an adapter gave no answer that counts: why, what it said instead, and whether it was
/// started.
#[derive(Debug)]
pub(crate) struct Silent {
    /// Why.
    pub(crate) fault: Box<Fault>,
    /// What it said.
    pub(crate) text: String,
    /// Whether it was started.
    pub(crate) is_started: bool,
}

impl Silent {
    /// That `adapter` was started, and then `why`, when it had said `text`: something may have
    /// been written.
    fn after(adapter: &Adapter, why: impl Display, text: String) -> Self {
        Self {
            fault: Box::new(Fault::told(
                Word::Failed.as_str(),
                format!(
                    "{} gave no answer: {why}; look at what it may have written",
                    adapter.program.display()
                ),
                FAILED,
            )),
            text,
            is_started: true,
        }
    }

    /// That it was not started, for `why`.
    fn before(why: impl Into<Fault>) -> Self {
        Self {
            fault: Box::new(why.into()),
            text: String::new(),
            is_started: false,
        }
    }
}

/// The request `id` for `operation` with `fields`.
pub(crate) fn request(id: &str, operation: &str, fields: Map<String, Value>) -> Map<String, Value> {
    let mut request = fields;
    for (name, value) in [
        ("schema", "ignibyte.request/1"),
        ("id", id),
        ("operation", operation),
    ] {
        request.insert(name.to_owned(), value.into());
    }
    request
}

/// Gives `adapter` the `request`, one of [`request`]'s, and gives its answer, done or not. What the
/// adapter says on the way goes to the error stream, but for `discover`, whose answer has it all.
/// It is given `PATH` and what the protocol hands on, and nothing else of the environment. `line`
/// is what was kept of a request that may write.
///
/// # Errors
///
/// `unreadable` when it cannot be started, and `failed` when it gave no answer to this request.
pub(crate) fn ask(
    adapter: &Adapter,
    request: &Map<String, Value>,
    line: Option<&Line>,
) -> Result<Answer, Silent> {
    let text_of = |name: &str| request.get(name).and_then(Value::as_str);
    let operation = text_of("operation").unwrap_or_default();
    if let Some(line) = line {
        line.start().map_err(Silent::before)?;
    }
    let handed = HANDED.iter().chain(&["PATH"]);
    let mut command = Command::new(&adapter.program);
    command.args(&adapter.words).arg(&adapter.prefix);
    if let Some(line) = line.filter(|_| adapter.is_own) {
        command
            .args(["--begun", &line.key])
            .args(["--parent", &process::id().to_string()]);
    }
    let mut child = command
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
        .map_err(|error| Silent::before(Refusal::io("start", &adapter.program)(error)))?;
    if let Some(mut input) = child.stdin.take() {
        // One that does not read its request has no answer, which is told below.
        let _ = input.write_all(Value::Object(request.clone()).to_string().as_bytes());
    }
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .map_or(Ok(0), |output| output.take(MOST).read_to_end(&mut bytes));
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let silent = |why: &dyn Display| Silent::after(adapter, why, text.clone());
    let status = child.wait().map_err(|error| silent(&error))?;
    read.map_err(|error| silent(&error))?;
    let whole = str::from_utf8(&bytes).map_err(|error| silent(&error))?;
    let answer = Answer::kept(whole).map_err(|why| silent(&why))?;
    if answer.id.as_deref() != text_of("id") || answer.operation.as_deref() != Some(operation) {
        return Err(silent(&"what it said is of another request"));
    }
    // This command hands a request on once. An answer of one that did not take it says nothing of
    // one that did.
    if let Some(line) = line.filter(|_| adapter.is_own) {
        let taker = line.taker().map_err(|why| silent(&why))?;
        let is_its = taker.map_or(answer.effect == "none", |by| by == child.id());
        if !is_its {
            return Err(silent(&"another process took the request, or none did"));
        }
    }
    if status.code() != Some(i32::from(answer.exit())) {
        return Err(silent(&format!(
            "it ended with {status}, and its answer says otherwise"
        )));
    }
    Ok(answer)
}
