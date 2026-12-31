//! `ignibyte.response/1`: what was done, what was started and what may have been written.

use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Reading;
use serde::Serialize;
use serde_json::Value;

use crate::fault::Fault;

/// The schema of an answer.
const SCHEMA: &str = "ignibyte.response/1";

/// The most diagnostics an answer has.
const DIAGNOSTICS: usize = 200;

/// What may have been written, never less than was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// Nothing, and no program of a release and no build was started. A tool may have been asked
    /// its version.
    None,
    /// Programs ran, and the project's own files are as they were.
    Read,
    /// Something was written, or may have been.
    Written,
}

/// What a program said: its last bytes, and how many there were.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Said {
    /// How many bytes it said in all.
    pub bytes: u64,
    /// The last of them.
    pub tail: String,
}

/// A program the adapter started itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Started {
    /// Its name.
    pub name: String,
    /// Where it is.
    pub path: PathBuf,
    /// The SHA-256 of its bytes, when it is of the release, which was held to it.
    pub sha256: Option<String>,
    /// What it was given.
    pub arguments: Vec<String>,
    /// How it ended. `null` when a signal ended it.
    pub exit: Option<i32>,
    /// What it said.
    pub said: Said,
}

/// The project an answer is of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Identity {
    /// Its folder.
    pub root: PathBuf,
    /// Its id.
    pub id: String,
    /// Its engine.
    pub engine: String,
    /// The commit of its release.
    pub revision: String,
    /// The SHA-256 of the release's document.
    pub document: String,
    /// The SHA-256 of its own file.
    pub file: String,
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

/// One thing that is wrong, of the project that was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    /// `error` or `warning`.
    pub level: String,
    /// What.
    pub says: String,
    /// The file, from the project's folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The line in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// The compiler's own name for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The package, when it is none of the project's.
    #[serde(rename = "crate", skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// The check that found it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
}

impl Diagnostic {
    /// An error that `says` what is wrong.
    pub(crate) fn error(says: impl Into<String>) -> Self {
        Self {
            level: "error".to_owned(),
            says: says.into(),
            ..Self::default()
        }
    }
}

/// Why it was not done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reason {
    /// One word, which never changes.
    pub word: &'static str,
    /// What is wrong, and what to do.
    pub says: String,
}

/// The answer to one request.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Response {
    /// `ignibyte.response/1`.
    pub schema: &'static str,
    /// The request's own `id`, when it could be told.
    pub id: Option<String>,
    /// The operation, when it could be told.
    pub operation: Option<String>,
    /// Whether it was done.
    pub ok: bool,
    /// Why not.
    pub error: Option<Reason>,
    /// What may have been written.
    pub effect: Effect,
    /// The programs that were started, in order.
    pub started: Vec<Started>,
    /// The project, once it was proven.
    pub project: Option<Identity>,
    /// What the operation found or made. It may be there beside an error.
    pub result: Option<Value>,
    /// What is wrong in the project.
    pub diagnostics: Vec<Diagnostic>,
}

impl Response {
    /// The code the adapter ends with: 0 done, 2 refused with nothing done, 1 for the rest.
    #[must_use]
    pub fn exit(&self) -> u8 {
        match (self.ok, self.effect) {
            (true, _) => 0,
            (false, Effect::None) => 2,
            (false, Effect::Read | Effect::Written) => 1,
        }
    }
}

/// What has come of a request so far. An operation that stops half way leaves in it all that was
/// done until then.
#[derive(Debug)]
pub(crate) struct Report {
    effect: Effect,
    started: Vec<Started>,
    project: Option<Identity>,
    result: Option<Value>,
    diagnostics: Vec<Diagnostic>,
}

impl Report {
    /// Nothing yet.
    pub(crate) fn new() -> Self {
        Self {
            effect: Effect::None,
            started: Vec::new(),
            project: None,
            result: None,
            diagnostics: Vec::new(),
        }
    }

    /// Says that at least `effect` may have come about.
    pub(crate) fn raise(&mut self, effect: Effect) {
        self.effect = self.effect.max(effect);
    }

    /// Says that the project's own files were compared and are as they were, when nothing was
    /// written `before` either.
    pub(crate) fn settle(&mut self, before: Effect) {
        self.effect = before.max(Effect::Read);
    }

    /// What may have been written so far.
    pub(crate) fn effect(&self) -> Effect {
        self.effect
    }

    /// Keeps a program that was started.
    pub(crate) fn start(&mut self, one: Started) {
        self.started.push(one);
    }

    /// Says which project it is of.
    pub(crate) fn of(&mut self, reading: &Reading) {
        self.project = Some(Identity::of(reading));
    }

    /// Says what was found or made.
    pub(crate) fn result(&mut self, result: Value) {
        self.result = Some(result);
    }

    /// Keeps what is wrong in the project, as far as there is room.
    pub(crate) fn diagnose(&mut self, one: Diagnostic) {
        if self.diagnostics.len() < DIAGNOSTICS {
            self.diagnostics.push(one);
        }
    }

    /// The answer to the request `id`, which was `done` or was not.
    pub(crate) fn answer(
        self,
        (id, operation): (Option<String>, Option<String>),
        done: Result<(), Fault>,
    ) -> Response {
        let error = done.err().map(|fault| Reason {
            word: fault.word(),
            says: fault.says().to_owned(),
        });
        Response {
            schema: SCHEMA,
            id,
            operation,
            ok: error.is_none(),
            error,
            effect: self.effect,
            started: self.started,
            project: self.project,
            result: self.result,
            diagnostics: self.diagnostics,
        }
    }
}

/// `path` as it is told: from `root` when it is in it.
pub(crate) fn told(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}
