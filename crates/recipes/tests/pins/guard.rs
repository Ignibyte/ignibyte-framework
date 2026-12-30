//! The `workflow` recipe and the guard its hooks call: what each client
//! sends, in each phase, and what the guard answers. Exit 0 lets a call
//! through and exit 2 refuses it; a client reads any other as a fault and
//! lets the call through.

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;
use std::process::Stdio;

use serde_json::json;

use crate::client;
use crate::client::Client;
use crate::client::Kind;
use crate::support;
use crate::workflow;

/// What a hook sends for `tool` with `input`, the JSON of its fields, in
/// `app`.
fn payload(app: &Path, tool: &str, input: &str) -> String {
    format!(
        "{{\"session_id\":\"s\",\"hook_event_name\":\"PreToolUse\",\"cwd\":\"{}\",\"tool_name\":\
         \"{tool}\",\"tool_input\":{{{input}}}}}",
        app.display()
    )
}

/// Claude Code about to write `path`.
fn claude(app: &Path, path: &str) -> String {
    let path = app.join(path);
    payload(
        app,
        "Write",
        &format!("\"file_path\":\"{}\",\"content\":\"\"", path.display()),
    )
}

/// Codex about to patch `path`, beside a file it may always write.
fn codex(app: &Path, path: &str) -> String {
    payload(
        app,
        "apply_patch",
        &format!(
            "\"command\":\"*** Begin Patch\\n*** Update File: docs/a.md\\n@@\\n-a\\n+b\\n*** Add \
             File: {path}\\n+x\\n*** End Patch\\n\""
        ),
    )
}

/// Either client about to run `command`.
pub(crate) fn bash(app: &Path, command: &str) -> String {
    let command = command
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    payload(app, "Bash", &format!("\"command\":\"{command}\""))
}

/// Holds the guard's answer to `sent` in `app`: refused, with `Some` text in
/// its reason, or let through.
pub(crate) fn answers(app: &Path, sent: &str, wanted: Option<&str>) -> Result<(), String> {
    let fault = |error: std::io::Error| format!("cannot run the guard: {error}");
    let mut child = Command::new(env!("CARGO_BIN_EXE_ignibyte"))
        .args(["wf", "guard"])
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
    let said = String::from_utf8_lossy(&output.stderr);
    let right = match wanted {
        Some(reason) => output.status.code() == Some(2) && said.contains(reason),
        None => output.status.code() == Some(0) && output.stdout.is_empty(),
    };
    if right && wanted.is_none() {
        // The call is made, and its client says so.
        let over = sent.replace("\"PreToolUse\"", "\"PostToolUse\"");
        return client::hook(app, "PostToolUse", &over).map(|_| ());
    }
    if right {
        Ok(())
    } else {
        Err(format!(
            "the guard must answer {wanted:?} to {sent}; it exited {:?}: {said}",
            output.status.code()
        ))
    }
}

/// Holds both clients' writes of `path` to one answer.
fn writes(app: &Path, path: &str, wanted: Option<&str>) -> Result<(), String> {
    answers(app, &claude(app, path), wanted)?;
    answers(app, &codex(app, path), wanted)
}

#[test]
fn the_workflow_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("workflow-golden", &support::seed())?;
    support::done(&app, &["make:workflow"])?;
    support::hold(&support::folder("recipes/workflow/golden"), &app)?;
    support::refused(
        &app,
        &["make:workflow"],
        &["`.claude/settings.json` exists"],
    )?;
    for file in [".claude/settings.json", ".codex/hooks.json"] {
        let held = fs::read_to_string(app.join(file)).map_err(|error| error.to_string())?;
        fs::write(app.join(file), "{}\n").map_err(|error| error.to_string())?;
        support::refused(
            &app,
            &["regenerate", "--check"],
            &[&format!("stale {file}")],
        )?;
        fs::write(app.join(file), held).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[test]
fn a_write_waits_for_its_phase() -> Result<(), String> {
    let app = workflow::committed("guard-writes")?;
    let none = "no run is open";
    for (path, wanted) in [
        ("src/a.rs", Some(none)),
        ("specs/a.spec.toml", Some(none)),
        ("docs/a.md", None),
        // A gap is found at any moment, with a run open or not.
        ("GAPS.md", None),
        ("docs/../src/a.rs", Some(none)),
        ("vibe/A.html", None),
        ("vibe/../src/a.rs", Some(none)),
        ("runs/a.run.jsonl", Some("`ignibyte wf` alone writes")),
        ("../another/a.rs", None),
    ] {
        writes(&app, path, wanted)?;
    }

    support::done(&app, &["wf", "start", workflow::NAME])?;
    workflow::spec(&app)?;
    for (path, wanted) in [
        ("src/a.rs", Some("is at `plan`")),
        ("Cargo.toml", Some("is at `plan`")),
        ("specs/a.spec.toml", None),
        ("product/product.toml", None),
        (workflow::RECORD, Some("`ignibyte wf` alone writes")),
    ] {
        writes(&app, path, wanted)?;
    }

    // The spec names one ruler, and the run may change that one alone.
    let file = app.join("specs/clear-the-list.spec.toml");
    let text = fs::read_to_string(&file).map_err(|error| error.to_string())?;
    fs::write(
        &file,
        text.replace("rulers = []", "rulers = [\"package.json\"]"),
    )
    .map_err(|error| error.to_string())?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["wf", "pass"])?;
    for (path, wanted) in [
        ("src/a.rs", None),
        ("product/product.toml", None),
        ("package.json", None),
        ("Cargo.toml", Some("does not name it in `rulers`")),
        (
            ".claude/settings.json",
            Some("does not name it in `rulers`"),
        ),
        ("src/.gitignore", Some("does not name it in `rulers`")),
        ("specs/a.spec.toml", Some("wf reopen plan")),
    ] {
        writes(&app, path, wanted)?;
    }

    let begun = "\"event\":\"begun\",\"run\":\"clear-the-list\",\"base\":\"abc\"";
    let (plan, code) = (
        workflow::passed("plan", "t", "p"),
        workflow::passed("code", "t", "p"),
    );
    fs::write(
        app.join(workflow::RECORD),
        workflow::forged(&[begun, &plan, &code]),
    )
    .map_err(|error| error.to_string())?;
    writes(&app, "src/a.rs", Some("wf reopen code"))?;
    writes(&app, "docs/a.md", None)?;

    // A record that breaks a law lets nothing through.
    fs::write(app.join(workflow::RECORD), workflow::forged(&[&plan]))
        .map_err(|error| error.to_string())?;
    writes(&app, "src/a.rs", Some("this cannot be judged"))
}

#[test]
fn a_commit_is_of_a_completed_run() -> Result<(), String> {
    let app = workflow::committed("guard-commits")?;
    let commit = bash(&app, "git commit -m x");
    // Nothing of the app changed.
    answers(&app, &commit, None)?;
    fs::create_dir_all(app.join("docs")).map_err(|error| error.to_string())?;
    fs::write(app.join("docs/a.md"), "a\n").map_err(|error| error.to_string())?;
    answers(&app, &commit, None)?;
    workflow::git(&app, &["add", "--all"])?;
    workflow::git(&app, &["commit", "--quiet", "--message", "a document"])?;

    support::done(&app, &["wf", "start", workflow::NAME])?;
    workflow::spec(&app)?;
    support::edit(&app, "product/product.toml", "One person", "A person")?;
    support::done(&app, &["wf", "pass"])?;
    for command in [
        "git commit -m x",
        "git -c a.b=c commit -F m",
        "cd . && git add -A; git commit",
        "bash -c 'git commit -m x'",
        "echo \"$(git commit -m x)\"",
        "git \\\n  commit",
        "/usr/bin/git -C . commit",
    ] {
        answers(
            &app,
            &bash(&app, command),
            Some("the run `clear-the-list` is open"),
        )?;
    }
    for command in ["git status", "git -C /tmp commit", "echo git; ls commit"] {
        answers(&app, &bash(&app, command), None)?;
    }

    // The tree and the promise plan passed on, carried to the end by hand.
    let record = fs::read_to_string(app.join(workflow::RECORD)).map_err(|e| e.to_string())?;
    let field = |name: &str| {
        record
            .split_once(&format!("\"{name}\":\""))
            .and_then(|(_, after)| after.split('"').next())
            .unwrap_or_default()
            .to_owned()
    };
    let begun = format!(
        "\"event\":\"begun\",\"run\":\"clear-the-list\",\"base\":\"{}\"",
        field("base")
    );
    let passes = ["plan", "code", "test", "document", "complete"]
        .map(|phase| workflow::passed(phase, &field("tree"), &field("promise")));
    let mut events = vec![begun.as_str()];
    events.extend(passes.iter().map(String::as_str));
    fs::write(app.join(workflow::RECORD), workflow::forged(&events))
        .map_err(|error| error.to_string())?;
    answers(&app, &commit, None)?;
    fs::write(app.join("src/late.rs"), "").map_err(|error| error.to_string())?;
    answers(&app, &commit, Some("no completed run made it what it is"))
}

#[test]
fn what_cannot_be_judged_is_refused() -> Result<(), String> {
    let app = workflow::committed("guard-unread")?;
    for (sent, reason) in [
        (String::new(), "is not one"),
        ("{}".to_owned(), "is not one"),
        (payload(&app, "Write", ""), "names no `file_path`"),
        (payload(&app, "Bash", ""), "names no `command`"),
        (
            payload(&app, "apply_patch", "\"command\":\"nothing\""),
            "the patch names no file",
        ),
    ] {
        answers(&app, &sent, Some(reason))?;
    }
    answers(&app, &payload(&app, "Read", ""), None)
}

/// Holds the hooks a recipe wrote in `file` to run `ignibyte` for `event`, whatever the tool.
fn registered(app: &Path, file: &str, event: &str) -> Result<(), String> {
    let text = fs::read_to_string(app.join(file)).map_err(|error| error.to_string())?;
    let hooks: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{file}: {error}"))?;
    let program = if event == "PreToolUse" {
        "ignibyte wf guard"
    } else {
        "ignibyte wf after"
    };
    let groups = hooks.pointer(&format!("/hooks/{event}"));
    let heard = groups
        .and_then(serde_json::Value::as_array)
        .is_some_and(|groups| {
            groups.iter().any(|group| {
                let command = group.pointer("/hooks/0/command");
                let command = command.and_then(serde_json::Value::as_str);
                group.get("matcher").is_none()
                    && command.is_some_and(|command| command.contains(program))
            })
        });
    if heard {
        Ok(())
    } else {
        Err(format!(
            "`{file}` must run `{program}` for every `{event}`; it has {groups:?}"
        ))
    }
}

#[test]
fn a_reading_is_told_in_the_shapes_of_each_client() -> Result<(), String> {
    let made = support::scratch("reading-shapes", &support::seed())?;
    support::done(&made, &["make:workflow"])?;
    for (kind, file, hooks) in [
        (
            Kind::Claude,
            "tests/pins/fixtures/client/claude.jsonl",
            ".claude/settings.json",
        ),
        (
            Kind::Codex,
            "tests/pins/fixtures/client/codex.jsonl",
            ".codex/hooks.json",
        ),
        (
            Kind::Script,
            "tests/pins/fixtures/client/codex-script.jsonl",
            ".codex/hooks.json",
        ),
    ] {
        let app = Path::new("/app");
        let mut client = Client::new(app, kind, "session");
        let call = client.shell("ignibyte wf read entity:Task");
        let told = json!({
            "tool_name": call.tool,
            "tool_input": call.input,
            "tool_use_id": call.id,
        });
        let mut over = told.clone();
        if let Some(over) = over.as_object_mut() {
            let response = match kind {
                Kind::Claude => json!({ "stdout": "<the page>" }),
                Kind::Codex | Kind::Script => json!("<the page>"),
            };
            over.insert("tool_response".to_owned(), response);
        }
        let mut lines = vec![
            client.sent("PreToolUse", told.clone()),
            client.sent("PostToolUse", over.clone()),
        ];
        match kind {
            Kind::Claude => {
                if let Some(over) = over.as_object_mut() {
                    over.insert("tool_response".to_owned(), json!("<the page>"));
                }
                lines.push(client.sent("PostToolBatch", json!({ "tool_calls": [over] })));
            }
            Kind::Codex | Kind::Script => {
                let request = json!({
                    "kind": "sampling",
                    "request_id": "request",
                    "attempt_number": 1,
                    "thread_id": "session",
                });
                lines.insert(0, client.sent("PreModelRequest", request.clone()));
                let mut answered = request;
                if let Some(answered) = answered.as_object_mut() {
                    answered.insert("status".to_owned(), json!("completed"));
                    answered.insert("response_id".to_owned(), json!("response"));
                }
                lines.insert(1, client.sent("PostModelRequest", answered));
            }
        }
        for line in &lines {
            let event = line.get("hook_event_name").and_then(|name| name.as_str());
            registered(&made, hooks, event.unwrap_or_default())?;
        }
        let lines: Vec<String> = lines.iter().map(|line| format!("{line}\n")).collect();
        support::hold_text(file, &lines.concat())?;
    }
    Ok(())
}

#[test]
fn a_tool_that_reads_nothing_is_let_through_whatever_the_log_holds() -> Result<(), String> {
    let app = workflow::committed("guard-any-tool")?;
    support::done(&app, &["wf", "start", workflow::NAME])?;
    let client = Client::new(&app, Kind::Claude, "s");
    // A tool with no input, and one whose log cannot be read.
    let bare = json!({ "tool_name": "ListAgents", "tool_use_id": "one" });
    let read = json!({
        "tool_name": "Bash",
        "tool_use_id": "two",
        "tool_input": { "command": "ignibyte wf read entity:Task" },
    });
    let passes = |told: &serde_json::Value, code: i32| -> Result<(), String> {
        let answer = client.tell("PreToolUse", told.clone())?;
        if answer.code == Some(code) {
            Ok(())
        } else {
            Err(format!("the guard must exit {code} for {told}: {answer:?}"))
        }
    };
    passes(&bare, 0)?;
    passes(&read, 0)?;
    let log = app.join("target/ignibyte/heard.jsonl");
    fs::remove_file(&log).map_err(|error| error.to_string())?;
    fs::create_dir(&log).map_err(|error| error.to_string())?;
    passes(&bare, 0)?;
    passes(&read, 2)
}
