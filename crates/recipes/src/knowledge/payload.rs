//! What a client sends its hooks, as an entry of the log. The two clients name most
//! things alike; `turn_id` is Codex's alone.

use serde_json::Value;

use crate::knowledge::log::Act;
use crate::knowledge::log::Agent;
use crate::knowledge::log::Call;
use crate::knowledge::log::Client;
use crate::knowledge::log::Entry;
use crate::knowledge::log::Reported;
use crate::knowledge::log::Request;
use crate::knowledge::log::What;
use crate::knowledge::log::Who;

/// What a call that reads begins with.
const READ: &str = "ignibyte wf read";

/// What one that reads holds, however it is wrapped.
const READS: &str = "wf read";

/// The option that names a page.
pub(super) const TOOK: &str = "--took";

/// How long a page's name is.
const NAME: usize = 32;

/// The characters a plain command has none of: with one of them a shell does more
/// than run it, or gives another its output.
const SHELL: [char; 17] = [
    '$', '`', '\\', '\n', '\r', '|', '&', ';', '<', '>', '(', ')', '{', '}', '*', '?', '#',
];

/// The word of `value` at `key`; none when it is not there, or is empty or no text.
fn word(value: &Value, key: &str) -> Option<String> {
    let word = value.get(key)?.as_str()?;
    (!word.is_empty()).then(|| word.to_owned())
}

/// Whose `payload` is; none when it names no session.
fn who(payload: &Value) -> Option<Who> {
    let keys = ["agent_id", "agent_type"];
    let agent = match (keys.map(|key| word(payload, key))).as_slice() {
        [Some(id), Some(kind)] => Agent::Child(id.clone(), kind.clone()),
        _ if keys.iter().all(|key| payload.get(*key).is_none()) => Agent::Main,
        _ => Agent::Unclear,
    };
    Some(Who {
        session: word(payload, "session_id")?,
        agent,
    })
}

/// The client that sent `payload`.
pub(super) fn client(payload: &Value) -> Client {
    if payload.get("turn_id").is_some() {
        Client::Codex
    } else {
        Client::Claude
    }
}

/// The call `told` tells of, in `payload`: they are one, but in a batch.
fn call(payload: &Value, told: &Value) -> Call {
    let client = client(payload);
    let turn = match client {
        Client::Codex => "turn_id",
        Client::Claude => "prompt_id",
    };
    Call {
        client,
        who: who(payload),
        turn: word(payload, turn),
        id: word(told, "tool_use_id"),
        tool: word(told, "tool_name"),
        input: rustal_wf::digest(
            &told
                .get("tool_input")
                .map(Value::to_string)
                .unwrap_or_default(),
        ),
    }
}

/// The request `payload` tells of.
fn request(payload: &Value) -> Request {
    Request {
        who: who(payload),
        turn: word(payload, "turn_id"),
        thread: word(payload, "thread_id"),
        id: word(payload, "request_id"),
        attempt: payload.get("attempt_number").and_then(Value::as_u64),
        kind: word(payload, "kind"),
    }
}

/// What the call of `payload` runs, and nothing it says of itself.
fn run(payload: &Value) -> String {
    let input = payload.get("tool_input").unwrap_or(&Value::Null);
    if client(payload) == Client::Codex {
        return input.to_string();
    }
    let key = match payload.get("tool_name").and_then(Value::as_str) {
        Some("Bash" | "Monitor") => "command",
        Some("REPL") => "code",
        _ => return String::new(),
    };
    let text = input.get(key).and_then(Value::as_str);
    text.unwrap_or_default().to_owned()
}

/// The digests of what in `text` may name a page.
fn names(text: &str) -> Vec<String> {
    text.split(|c: char| !matches!(c, '0'..='9' | 'a'..='f'))
        .filter(|run| run.len() == NAME)
        .map(rustal_wf::digest)
        .collect()
}

/// The digests that name a page in `log`.
fn known(log: &[Entry]) -> Vec<&String> {
    log.iter()
        .filter_map(|entry| match &entry.what {
            What::Printed(one) => Some(&one.token),
            What::After {
                delivery: Some(one),
                ..
            } => Some(&one.challenge),
            _ => None,
        })
        .collect()
}

/// The words of `command` when it is a reading and nothing else, as it was typed.
fn plain(command: &str) -> Option<Vec<&str>> {
    let rest = command.strip_prefix(READ)?;
    let mut quote = None;
    for one in rest.chars() {
        match quote {
            Some(mark) if one == mark => quote = None,
            None if matches!(one, '\'' | '"') => quote = Some(one),
            None if SHELL.contains(&one) => return None,
            Some(_) if one == '\n' => return None,
            // In single quotes a shell reads nothing.
            Some('"') if matches!(one, '$' | '`' | '\\') => return None,
            Some(_) | None => {}
        }
    }
    let is_word = rest.is_empty() || rest.starts_with(' ');
    (quote.is_none() && is_word).then(|| rest.split(' ').filter(|word| !word.is_empty()).collect())
}

/// What the call of `payload` does, as far as a reading goes.
fn act(payload: &Value) -> Act {
    let tool = payload.get("tool_name").and_then(Value::as_str);
    let tool = tool.unwrap_or_default();
    let is_agents = matches!(tool, "Agent" | "Task")
        || tool.ends_with("spawn_agent")
        || tool.ends_with("wait_agent");
    if is_agents {
        return Act::Agents;
    }
    let input = payload.get("tool_input").unwrap_or(&Value::Null);
    let is_behind = input
        .get("run_in_background")
        .is_some_and(|value| *value != Value::Bool(false));
    let command = input.get("command").and_then(Value::as_str);
    if let Some(command) = command.filter(|_| tool == "Bash" && !is_behind)
        && let Some(words) = plain(command)
    {
        if !words.contains(&TOOK) {
            return Act::Read;
        }
        let is_named = |(at, word): (usize, &&str)| {
            if at % 2 == 0 {
                *word == TOOK
            } else {
                names(word).len() == 1 && word.len() == NAME
            }
        };
        if words.len() % 2 == 0 && words.iter().enumerate().all(is_named) {
            return Act::Took;
        }
    }
    if matches!(tool, "Bash" | "Monitor" | "REPL") && run(payload).contains(READS) {
        Act::Loud
    } else {
        Act::Other
    }
}

/// The digest of the one text a report gives a model; none when there is none, or
/// more than one.
fn output(response: Option<&Value>) -> Option<String> {
    let text = match response? {
        Value::String(text) => text,
        Value::Array(parts) => {
            let [part] = parts.as_slice() else {
                return None;
            };
            let is_text = part.get("type").and_then(Value::as_str) == Some("text");
            part.get("text")
                .and_then(Value::as_str)
                .filter(|_| is_text)?
        }
        _ => return None,
    };
    Some(rustal_wf::digest(text))
}

/// What `payload` tells, to go after `log`; none for an event nothing is made of.
pub(super) fn read(payload: &Value, log: &[Entry]) -> Option<What> {
    let known = known(log);
    let event = payload.get("hook_event_name").and_then(Value::as_str)?;
    let session = word(payload, "session_id");
    Some(match event {
        "PreToolUse" => {
            let act = act(payload);
            let mut names = names(&run(payload));
            // A page that is named without being known is held by its naming.
            if act != Act::Took {
                names.retain(|name| known.contains(&name));
            }
            What::Before {
                call: call(payload, payload),
                act,
                names,
            }
        }
        "PostToolUse" => {
            let response = payload.get("tool_response").map(Value::to_string);
            let mut holds = names(&response.unwrap_or_default());
            let is_codex = client(payload) == Client::Codex;
            holds.retain(|name| is_codex && known.contains(&name));
            What::After {
                call: call(payload, payload),
                holds,
                delivery: None,
            }
        }
        "PostToolUseFailure" | "PermissionDenied" => What::Closed {
            id: word(payload, "tool_use_id"),
        },
        "PostToolBatch" => {
            let calls = payload.get("tool_calls").and_then(Value::as_array);
            let calls = calls.map(Vec::as_slice).unwrap_or_default().iter();
            What::Batch {
                calls: calls
                    .map(|told| Reported {
                        call: call(payload, told),
                        output: output(told.get("tool_response")),
                    })
                    .collect(),
            }
        }
        "PreModelRequest" => What::Asked {
            request: request(payload),
        },
        "PostModelRequest" => What::Answered {
            request: request(payload),
            status: word(payload, "status"),
            response: word(payload, "response_id"),
        },
        "SubagentStart" => What::Started { who: who(payload) },
        "SubagentStop" => What::Stopped { who: who(payload) },
        "SessionStart" => What::Ended {
            session,
            is_new: matches!(
                payload.get("source").and_then(Value::as_str),
                Some("startup" | "resume")
            ),
        },
        "SessionEnd" | "PreCompact" | "PostCompact" => What::Ended {
            session,
            is_new: false,
        },
        "Interrupt" | "StopFailure" => What::Interrupted { session },
        _ => return None,
    })
}
