//! An adapter's answer as a person reads it.

use std::fmt::Write;

use serde_json::Value;

use crate::ask::Answer;
use crate::fault::Fault;

/// What came of a request: its answer as it came, a summary, and why it was not done.
#[derive(Debug)]
pub struct Told {
    /// The answer, `ignibyte.response/1`.
    pub text: String,
    /// What was found or made, a line each.
    pub summary: String,
    /// Why not, if it was not done.
    pub fault: Option<Fault>,
}

/// The text of the field `name` of `value`.
pub(crate) fn field<'value>(value: &'value Value, name: &str) -> &'value str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// The list `name` of `value`.
pub(crate) fn list<'value>(value: &'value Value, name: &str) -> &'value [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// A fault of the project, on one line.
fn diagnostic(its: &Value) -> String {
    let mut line = field(its, "level").to_owned();
    // Of a red check, and not of a file.
    let check = field(its, "check");
    if !check.is_empty() {
        line.push_str(": ");
        line.push_str(check);
    }
    let file = field(its, "file");
    if !file.is_empty() {
        line.push_str(": ");
        line.push_str(file);
        if let Some(at) = its.get("line").and_then(Value::as_u64) {
            // Nothing written to a text can fail.
            let _ = write!(line, ":{at}");
        }
    }
    let says = field(its, "says");
    if !says.is_empty() {
        line.push_str(": ");
        line.push_str(says);
    }
    line
}

impl Told {
    /// What `answer` comes to.
    pub(crate) fn of(answer: Answer) -> Self {
        let its = &answer.result;
        let mut lines: Vec<String> = answer.diagnostics.iter().map(diagnostic).collect();
        if let Some(project) = answer
            .project
            .as_ref()
            .filter(|_| its.get("root").is_some())
        {
            lines.push(format!("made {}", project.root.display()));
        }
        for path in list(its, "changed") {
            lines.push(format!("changed {}", path.as_str().unwrap_or_default()));
        }
        let writes = its.get("writes").map(|writes| list(writes, "writes"));
        for one in writes.unwrap_or_default() {
            lines.push(format!("would write {}", field(one, "path")));
        }
        for one in list(its, "binaries") {
            let (path, sha256) = (field(one, "path"), field(one, "sha256"));
            lines.push(format!("built {path} {sha256}"));
        }
        for one in list(its, "checks") {
            let is_green = one
                .get("passed")
                .and_then(Value::as_bool)
                .unwrap_or_default();
            let word = if is_green { "passed" } else { "failed" };
            lines.push(format!("{word} {}", field(one, "name")));
        }
        let state = its.get("lock").map(|lock| field(lock, "state"));
        if let Some(state) = state.filter(|state| !state.is_empty() && *state != "recorded") {
            lines.push(format!(
                "the project's lock is `{state}`; `ignibyte doctor` says what to do"
            ));
        }
        Self {
            summary: lines.join("\n"),
            fault: answer.fault(),
            text: answer.text,
        }
    }
}
