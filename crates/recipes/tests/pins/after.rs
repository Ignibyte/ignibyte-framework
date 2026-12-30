//! `ignibyte wf after`: what each client's agent is told once a call is over.
//! The payloads are those Claude Code 2.1.357 and codex-cli 0.179.0 sent.

use std::io::Write as _;
use std::path::Path;
use std::process::Command;
use std::process::Stdio;

use serde_json::json;

use crate::client::Client;
use crate::client::Kind;
use crate::explain;
use crate::support;
use crate::wall;
use crate::workflow;

/// What the hook says to `event` of `tool` with `input` in `session`.
fn said(app: &Path, session: &str, event: &str, tool: &str, input: &str) -> Result<String, String> {
    let sent = format!(
        "{{\"session_id\":\"{session}\",\"cwd\":\"{}\",\"hook_event_name\":\"{event}\",\
         \"tool_name\":\"{tool}\",\"tool_input\":{input},\"tool_response\":{{}}}}",
        app.display()
    );
    let fault = |error: std::io::Error| format!("cannot run the hook: {error}");
    let mut child = Command::new(env!("CARGO_BIN_EXE_ignibyte"))
        .args(["wf", "after"])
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
    if output.status.code() == Some(0) && output.stderr.is_empty() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "the hook refuses nothing, and exited {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// Holds `said` to an answer for `event` that names each of `wanted`; to none
/// when nothing is wanted.
fn tells(said: &str, event: &str, wanted: &[&str]) -> Result<(), String> {
    let is_right = if wanted.is_empty() {
        said.is_empty()
    } else {
        said.starts_with("{\"hookSpecificOutput\":{\"additionalContext\":\"")
            && said.contains(&format!("\"hookEventName\":\"{event}\""))
            && wanted.iter().all(|want| said.contains(want))
    };
    if is_right {
        Ok(())
    } else {
        Err(format!("the hook must tell {wanted:?} on {event}: {said}"))
    }
}

/// The two pages that are owed for the file.
const BOTH: [&str; 3] = [
    "src/services/hold.rs is git:",
    "docs/desk.md:3",
    "docs/holds.md:3",
];

/// What each client sends once a tool wrote.
const WRITES: [(&str, &str, &str); 6] = [
    (
        "PostToolUse",
        "Edit",
        "{\"file_path\":\"src/services/hold.rs\"}",
    ),
    (
        "PostToolUse",
        "Bash",
        "{\"command\":\"sed -i s/48/24/ src/services/hold.rs\"}",
    ),
    (
        "PostToolUseFailure",
        "Bash",
        "{\"command\":\"bash gen.sh; false\"}",
    ),
    (
        "PostToolUse",
        "apply_patch",
        "{\"command\":\"*** Begin Patch\\n*** End Patch\"}",
    ),
    (
        "PostToolUse",
        "mcp__files__write",
        "{\"to\":\"src/services/hold.rs\"}",
    ),
    ("PostToolUse", "write_stdin", "{\"session_id\":1}"),
];

#[test]
fn a_write_of_any_tool_is_told_once() -> Result<(), String> {
    let app = explain::coding("after-writes")?;
    for (nth, (event, tool, input)) in WRITES.into_iter().enumerate() {
        let session = format!("s{nth}");
        tells(&said(&app, &session, event, tool, input)?, event, &[])?;
        explain::hold(&app, "24")?;
        let first = said(&app, &session, event, tool, input)?;
        tells(&first, event, &BOTH)?;
        if nth == 0 {
            support::hold_text("tests/pins/fixtures/after/told.json", &first)?;
        }
        tells(&said(&app, &session, event, tool, input)?, event, &[])?;
        tells(
            &said(&app, &session, "PostToolUse", "Read", "{}")?,
            event,
            &[],
        )?;
        // Other bytes are another change, and so are the same ones come back.
        explain::hold(&app, "12")?;
        tells(&said(&app, &session, event, tool, input)?, event, &BOTH)?;
        explain::hold(&app, "48")?;
        tells(&said(&app, &session, event, tool, input)?, event, &[])?;
        explain::hold(&app, "12")?;
        tells(&said(&app, &session, event, tool, input)?, event, &BOTH)?;
        explain::hold(&app, "48")?;
    }
    Ok(())
}

#[test]
fn a_session_that_begins_again_is_told_all_that_is_owed() -> Result<(), String> {
    let app = explain::coding("after-resume")?;
    let start = "SessionStart";
    tells(&said(&app, "a", start, "", "{}")?, start, &[])?;
    explain::hold(&app, "24")?;
    tells(
        &said(&app, "a", "PostToolUse", "Bash", "{}")?,
        "PostToolUse",
        &BOTH,
    )?;
    for session in ["a", "a", "b"] {
        tells(&said(&app, session, start, "", "{}")?, start, &BOTH)?;
    }
    // A page mended with no hook at hand is seen by the next.
    support::edit(&app, explain::HOLDS, "for 48 hours", "for 24 hours")?;
    tells(
        &said(&app, "a", "PostToolUse", "Edit", "{}")?,
        "PostToolUse",
        &[],
    )?;
    explain::hold(&app, "12")?;
    tells(&said(&app, "a", start, "", "{}")?, start, &BOTH)?;
    workflow::held(&app, &["wiki", "record", explain::HOLDS], "is no update")
}

#[test]
fn a_file_with_no_section_and_many_at_once_are_told() -> Result<(), String> {
    let app = explain::coding("after-bare")?;
    let event = "PostToolUse";
    wall::put(&app, "src/services/new.rs", "// New.\n")?;
    tells(
        &said(&app, "s", event, "Write", "{}")?,
        event,
        &["bare src/services/new.rs", "<!-- explains"],
    )?;
    tells(&said(&app, "s", event, "Write", "{}")?, event, &[])?;
    for nth in 0..12 {
        wall::put(&app, &format!("src/services/n{nth}.rs"), "// New.\n")?;
    }
    let many = said(&app, "s", event, "Bash", "{}")?;
    tells(
        &many,
        event,
        &["and 3 more, which `ignibyte wiki check` lists"],
    )?;
    // Codex shows about 2500 tokens of it.
    if many.len() > 8000 {
        return Err(format!(
            "the hook says too much at once: {} bytes",
            many.len()
        ));
    }
    Ok(())
}

#[test]
fn a_new_file_is_told_while_a_spec_is_half_written() -> Result<(), String> {
    let app = explain::coding("after-half")?;
    let event = "PostToolUse";
    wall::put(&app, "entities/basket.entity.toml", "name = ")?;
    wall::put(&app, "src/services/new.rs", "// New.\n")?;
    let wanted = [
        "bare src/services/new.rs",
        "bare entities/basket.entity.toml",
    ];
    tells(&said(&app, "s", event, "Write", "{}")?, event, &wanted)?;
    tells(&said(&app, "s", event, "Write", "{}")?, event, &[])
}

#[test]
fn a_commit_that_went_past_the_guard_is_told() -> Result<(), String> {
    let app = explain::adopted("after-commit")?;
    let event = "PostToolUse";
    tells(&said(&app, "s", event, "Bash", "{}")?, event, &[])?;
    wall::put(&app, "docs/note.md", "A note.\n")?;
    wall::save(&app, "a document")?;
    tells(&said(&app, "s", event, "Bash", "{}")?, event, &[])?;
    wall::put(&app, "src/unseen.rs", "")?;
    wall::save(&app, "no run")?;
    let wanted = ["the commit just made does not hold", "no completed run"];
    tells(&said(&app, "s", event, "Bash", "{}")?, event, &wanted)?;
    let again = said(&app, "s", event, "Bash", "{}")?;
    if again.contains("commit just made") {
        return Err(format!("a commit is told once: {again}"));
    }
    Ok(())
}

#[test]
fn an_app_with_no_page_held_is_told_nothing_and_a_fault_is_told() -> Result<(), String> {
    let app = workflow::committed("after-none")?;
    let event = "PostToolUse";
    explain::hold(&app, "24")?;
    tells(&said(&app, "s", event, "Bash", "{}")?, event, &[])?;
    wall::put(&app, workflow::RECORD, "no record\n")?;
    tells(
        &said(&app, "s", event, "Bash", "{}")?,
        event,
        &["cannot be held", "is not a run's record"],
    )
}

/// The events a client tells `ignibyte` of, to which it says nothing.
const HEARD: [(Kind, &[&str]); 2] = [
    (
        Kind::Claude,
        &[
            "PostToolBatch",
            "PermissionDenied",
            "SubagentStart",
            "SubagentStop",
            "SessionEnd",
            "PreCompact",
            "PostCompact",
            "Interrupt",
            "StopFailure",
        ],
    ),
    (
        Kind::Codex,
        &[
            "PreModelRequest",
            "PostModelRequest",
            "SubagentStart",
            "SubagentStop",
            "SessionEnd",
            "PreCompact",
            "PostCompact",
        ],
    ),
];

#[test]
fn an_event_that_only_tells_is_answered_with_nothing() -> Result<(), String> {
    let app = explain::coding("after-heard")?;
    explain::hold(&app, "24")?;
    for (kind, events) in HEARD {
        let hooks = match kind {
            Kind::Claude => ".claude/settings.json",
            Kind::Codex | Kind::Script => ".codex/hooks.json",
        };
        let golden = support::folder("recipes/workflow/golden").join(hooks);
        let written = std::fs::read_to_string(&golden).map_err(|error| error.to_string())?;
        let client = Client::new(&app, kind, "heard");
        for event in events {
            if !written.contains(&format!("\"{event}\": [")) {
                return Err(format!("{hooks} must have a hook for {event}"));
            }
            // As it is, and with nothing of what it should have.
            for more in [json!({}), json!({ "session_id": null, "tool_calls": 1 })] {
                let answer = client.tell(event, more)?;
                if answer.code != Some(0) || !answer.stdout.is_empty() {
                    return Err(format!(
                        "{kind:?} {event} must be answered with nothing: {answer:?}"
                    ));
                }
            }
        }
    }
    // What is owed is still told by the first event that may tell it.
    tells(
        &said(&app, "heard", "PostToolUse", "Bash", "{}")?,
        "PostToolUse",
        &BOTH,
    )
}

#[test]
fn a_page_that_is_handed_over_is_all_the_hook_says() -> Result<(), String> {
    let app = explain::coding("after-page")?;
    support::done(&app, &["make:workflow"])?;
    explain::hold(&app, "24")?;
    let mut client = Client::new(&app, Kind::Codex, "page");
    let (_, handed) = client.bash("ignibyte wf read entity:Task")?;
    if !handed.starts_with("ignibyte: a copy of") || handed.contains("docs/desk.md:3") {
        return Err(format!("a page is handed over alone: {handed}"));
    }
    // What was owed meanwhile is told after the next call.
    client.asked()?;
    let call = client.shell("ls");
    client.before(&call)?;
    tells(&client.after(&call, "")?.stdout, "PostToolUse", &BOTH)
}
