//! A client's agent at work, played by script: the calls it makes, and the
//! payloads its hooks are sent for each, in the shapes Claude Code 2.1.358 and
//! codex-cli 0.179.0 sent. No model is asked, so what these pins hold is what
//! `ignibyte` makes of a payload, and nothing of a client.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

use rustal_wf::digest;
use serde_json::Value;
use serde_json::json;

/// Which client is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Claude Code.
    Claude,
    /// Codex, whose model calls a tool itself.
    Codex,
    /// Codex, whose model writes a script that calls it. The hooks are told of the inner
    /// call alone, and what the script gave the model by none of them.
    Script,
}

/// Each of them.
pub(crate) const EACH: [Kind; 3] = [Kind::Claude, Kind::Codex, Kind::Script];

/// Codex, in both of its ways.
pub(crate) const CODEX: [Kind; 2] = [Kind::Codex, Kind::Script];

/// What a hook answered.
#[derive(Debug)]
pub(crate) struct Answer {
    /// Its exit code.
    pub(crate) code: Option<i32>,
    /// What it printed.
    pub(crate) stdout: String,
    /// Why it refused.
    pub(crate) stderr: String,
}

/// A call an agent made, as its hooks are sent it.
#[derive(Clone, Debug)]
pub(crate) struct Call {
    /// Its id.
    pub(crate) id: String,
    /// The tool.
    pub(crate) tool: String,
    /// Its input.
    pub(crate) input: Value,
}

/// An agent of a client, in one session.
#[derive(Clone, Debug)]
pub(crate) struct Client {
    /// The app it works in.
    app: PathBuf,
    /// The client.
    kind: Kind,
    /// The session.
    pub(crate) session: String,
    /// The child it is; none for the main agent.
    pub(crate) agent: Option<String>,
    /// How many ids it has given.
    given: usize,
    /// The model request whose answer it is in.
    request: String,
}

impl Client {
    /// The main agent of a session of Claude Code no other has, in `app`.
    pub(crate) fn fresh(app: &Path) -> Self {
        static BEGUN: AtomicUsize = AtomicUsize::new(0);
        let nth = BEGUN.fetch_add(1, Ordering::Relaxed);
        Self::new(app, Kind::Claude, &format!("session{nth}"))
    }

    /// The main agent of the session `session` of `kind`, in `app`.
    pub(crate) fn new(app: &Path, kind: Kind, session: &str) -> Self {
        Self {
            app: app.to_owned(),
            kind,
            session: session.to_owned(),
            agent: None,
            given: 0,
            request: String::new(),
        }
    }

    /// A child of it, once it has begun.
    pub(crate) fn child(&self, name: &str) -> Result<Self, String> {
        let child = Self {
            agent: Some(name.to_owned()),
            given: self.given + 1000,
            ..self.clone()
        };
        child.tell("SubagentStart", json!({}))?;
        Ok(child)
    }

    /// An id no other of its calls has.
    fn id(&mut self, what: &str) -> String {
        self.given += 1;
        let agent = self.agent.as_deref().unwrap_or("main");
        format!("{what}_{}_{agent}_{}", self.session, self.given)
    }

    /// The id of a call. That of a script's begins with `exec-`, and a UUID follows.
    fn call(&mut self) -> String {
        let id = self.id("call");
        if self.kind == Kind::Script {
            let hash = digest(&id);
            let hash = hash.trim_start_matches("sha256:");
            let part = |from: usize, to: usize| hash.get(from..to).unwrap_or_default();
            let (first, second) = (part(0, 8), part(8, 12));
            let (third, fourth, last) = (part(12, 16), part(16, 20), part(20, 32));
            format!("exec-{first}-{second}-{third}-{fourth}-{last}")
        } else {
            id
        }
    }

    /// Sends the event `name` with `more` beside what each event has.
    pub(crate) fn tell(&self, name: &str, more: Value) -> Result<Answer, String> {
        hook(&self.app, name, &self.sent(name, more).to_string())
    }

    /// What it sends for the event `name`, with `more` beside what each event has.
    pub(crate) fn sent(&self, name: &str, more: Value) -> Value {
        let mut sent = json!({
            "session_id": self.session,
            "transcript_path": "/none",
            "cwd": self.app,
            "hook_event_name": name,
        });
        let turn = match self.kind {
            Kind::Claude => "prompt_id",
            Kind::Codex | Kind::Script => "turn_id",
        };
        if let (Some(sent), Value::Object(more)) = (sent.as_object_mut(), more) {
            // A child of Codex has a turn of its own.
            let own = self.agent.as_deref().unwrap_or("1");
            sent.insert(turn.to_owned(), json!(format!("turn-{own}")));
            if let Some(agent) = &self.agent {
                sent.insert("agent_id".to_owned(), json!(agent));
                sent.insert("agent_type".to_owned(), json!("default"));
            }
            sent.extend(more);
        }
        sent
    }

    /// A model request begins, and is answered whole.
    pub(crate) fn asked(&mut self) -> Result<(), String> {
        self.asks()?;
        self.answered("completed")
    }

    /// A model request begins. Only Codex tells of one.
    pub(crate) fn asks(&mut self) -> Result<(), String> {
        if self.kind == Kind::Claude {
            return Ok(());
        }
        self.request = self.id("request");
        self.tell("PreModelRequest", self.requested()).map(|_| ())
    }

    /// The request it is in ends with `status`.
    pub(crate) fn answered(&mut self, status: &str) -> Result<(), String> {
        if self.kind == Kind::Claude {
            return Ok(());
        }
        let mut more = self.requested();
        if let Some(more) = more.as_object_mut() {
            more.insert("status".to_owned(), json!(status));
            let response = format!("response of {}", self.request);
            more.insert("response_id".to_owned(), json!(response));
        }
        self.tell("PostModelRequest", more).map(|_| ())
    }

    /// The fields of its request.
    fn requested(&self) -> Value {
        json!({
            "kind": "sampling",
            "request_id": self.request,
            "attempt_number": 1,
            "thread_id": self.agent.as_ref().unwrap_or(&self.session),
        })
    }

    /// A call of the shell with `command`, before it is made.
    pub(crate) fn shell(&mut self, command: &str) -> Call {
        Call {
            id: self.call(),
            tool: "Bash".to_owned(),
            input: json!({ "command": command }),
        }
    }

    /// A call that writes `text` to `path`, before it is made.
    pub(crate) fn writing(&mut self, path: &str, text: &str) -> Call {
        let (tool, input) = match self.kind {
            Kind::Claude => (
                "Write",
                json!({ "file_path": self.app.join(path), "content": text }),
            ),
            Kind::Codex | Kind::Script => (
                "apply_patch",
                json!({ "command": format!("*** Begin Patch\n*** Add File: {path}\n+x\n*** End Patch\n") }),
            ),
        };
        Call {
            id: self.call(),
            tool: tool.to_owned(),
            input,
        }
    }

    /// Tells the hook that `call` is about to be made.
    pub(crate) fn before(&self, call: &Call) -> Result<Answer, String> {
        self.tell(
            "PreToolUse",
            json!({ "tool_name": call.tool, "tool_input": call.input, "tool_use_id": call.id }),
        )
    }

    /// Tells the hook that `call` is over, and gave `output`.
    pub(crate) fn after(&self, call: &Call, output: &str) -> Result<Answer, String> {
        let response = match self.kind {
            Kind::Claude => json!({ "stdout": output }),
            Kind::Codex | Kind::Script => json!(output),
        };
        self.tell(
            "PostToolUse",
            json!({
                "tool_name": call.tool,
                "tool_input": call.input,
                "tool_use_id": call.id,
                "tool_response": response,
            }),
        )
    }

    /// Tells the hook that an answer's `calls` are all over, each with what the
    /// model is given of it. Only Claude Code does.
    pub(crate) fn batch(&self, calls: &[(Call, String)]) -> Result<(), String> {
        if self.kind != Kind::Claude {
            return Ok(());
        }
        let calls: Vec<Value> = calls
            .iter()
            .map(|(call, output)| {
                json!({
                    "tool_name": call.tool,
                    "tool_input": call.input,
                    "tool_use_id": call.id,
                    "tool_response": output,
                })
            })
            .collect();
        self.tell("PostToolBatch", json!({ "tool_calls": calls }))
            .map(|_| ())
    }

    /// Makes the shell call `command`, alone in an answer, and gives what it
    /// printed and what its hook handed over.
    pub(crate) fn bash(&mut self, command: &str) -> Result<(String, String), String> {
        self.asked()?;
        let call = self.shell(command);
        self.made(&call)
    }

    /// Makes `call`, one of the shell, from its first hook to its last.
    pub(crate) fn made(&self, call: &Call) -> Result<(String, String), String> {
        let answer = self.before(call)?;
        if answer.code != Some(0) {
            return Err(format!("refused: {}", answer.stderr));
        }
        let command = call.input.get("command").and_then(Value::as_str);
        let output = run(&self.app, command.unwrap_or_default())?;
        let said = self.after(call, &output)?;
        self.batch(&[(call.clone(), output.clone())])?;
        Ok((output, context(&said.stdout)))
    }

    /// Writes `text` to the app's `path` in a call of its own.
    pub(crate) fn write(&mut self, path: &str, text: &str) -> Result<(), String> {
        self.asked()?;
        let call = self.writing(path, text);
        let answer = self.before(&call)?;
        if answer.code != Some(0) {
            return Err(format!("refused: {}", answer.stderr));
        }
        put(&self.app, path, text)?;
        self.after(&call, "written")?;
        self.batch(&[(call, "written".to_owned())])
    }

    /// Replaces the one `from` in the app's `path` by `to`, in a call of its own.
    pub(crate) fn edit(&mut self, path: &str, from: &str, to: &str) -> Result<(), String> {
        let text =
            fs::read_to_string(self.app.join(path)).map_err(|error| format!("{path}: {error}"))?;
        if text.matches(from).count() != 1 {
            return Err(format!("{path} must hold {from:?} once:\n{text}"));
        }
        self.write(path, &text.replace(from, to))
    }

    /// Reads `addresses`, as a command line has them, and gives for each page what
    /// names it: the token of Claude Code's page, or the challenge Codex was handed.
    pub(crate) fn read(&mut self, addresses: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        let mut page = 1;
        loop {
            let (printed, handed) =
                self.bash(&format!("ignibyte wf read --page {page} {addresses}"))?;
            let of: usize = printed
                .split_once(" of ")
                .and_then(|(_, after)| after.split(',').next()?.parse().ok())
                .ok_or_else(|| format!("no page was printed: {printed}"))?;
            out.push(self.named(&printed, &handed)?);
            if page >= of {
                return Ok(out);
            }
            page += 1;
        }
    }

    /// What names the page that was `printed`, and `handed` over.
    pub(crate) fn named(&self, printed: &str, handed: &str) -> Result<String, String> {
        // The page's own end names a token; a delivery's one marked line, its challenge,
        // which the sentence after it speaks of again.
        let found = match self.kind {
            Kind::Claude => printed.rsplit_once(", token "),
            Kind::Codex | Kind::Script => handed.split_once(" challenge "),
        };
        found
            .and_then(|(_, after)| after.get(..32))
            .map(str::to_owned)
            .ok_or_else(|| format!("nothing names the page: {printed}{handed}"))
    }

    /// Names each of `tokens`, a call for each.
    pub(crate) fn take(&mut self, tokens: &[String]) -> Result<(), String> {
        for token in tokens {
            self.bash(&format!("ignibyte wf read --took {token}"))?;
        }
        Ok(())
    }

    /// Reads `addresses` and names each page: each page in an answer of its own,
    /// named in the next.
    pub(crate) fn learn(&mut self, addresses: &str) -> Result<(), String> {
        let mut page = 1;
        loop {
            let (printed, handed) =
                self.bash(&format!("ignibyte wf read --page {page} {addresses}"))?;
            let of: usize = printed
                .split_once(" of ")
                .and_then(|(_, after)| after.split(',').next()?.parse().ok())
                .ok_or_else(|| format!("no page was printed: {printed}"))?;
            let token = self.named(&printed, &handed)?;
            self.take(&[token])?;
            if page >= of {
                return Ok(());
            }
            page += 1;
        }
    }
}

/// Sends `sent`, the event `name`, to the hook of `app`.
pub(crate) fn hook(app: &Path, name: &str, sent: &str) -> Result<Answer, String> {
    let which = if name == "PreToolUse" {
        "guard"
    } else {
        "after"
    };
    let fault = |error: std::io::Error| format!("cannot run the hook: {error}");
    let mut child = Command::new(env!("CARGO_BIN_EXE_ignibyte"))
        .args(["wf", which])
        .current_dir(app)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(fault)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(sent.as_bytes()).map_err(fault)?;
    }
    let output = child.wait_with_output().map_err(fault)?;
    Ok(Answer {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// What a client gives its model of `command`, run in `app` by a shell that finds
/// the built `ignibyte`: what it printed, less the white space at its end.
pub(crate) fn run(app: &Path, command: &str) -> Result<String, String> {
    let folder = Path::new(env!("CARGO_BIN_EXE_ignibyte"))
        .parent()
        .unwrap_or(Path::new("/"));
    let found = format!("PATH='{}':\"$PATH\"; {command}", folder.display());
    let output = Command::new("/bin/bash")
        .args(["-c", &found])
        .current_dir(app)
        .output()
        .map_err(|error| format!("cannot run bash: {error}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(text.trim_end().to_owned())
}

/// The text a hook that printed `answer` hands the agent; empty when it hands none.
fn context(answer: &str) -> String {
    serde_json::from_str::<Value>(answer)
        .ok()
        .and_then(|answer| {
            let output = answer.get("hookSpecificOutput")?;
            Some(output.get("additionalContext")?.as_str()?.to_owned())
        })
        .unwrap_or_default()
}

/// Writes `text` to the app's `path`, by no call.
fn put(app: &Path, path: &str, text: &str) -> Result<(), String> {
    let file = app.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    fs::write(&file, text).map_err(|error| format!("{path}: {error}"))
}
