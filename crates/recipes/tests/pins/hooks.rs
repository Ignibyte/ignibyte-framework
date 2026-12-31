//! Each hook of both clients, its command taken from the golden and run by `sh` as a client runs
//! it: a recorded app is answered by the front door the machine names, and by no `ignibyte` that
//! `PATH` finds; an app with no record by the one in `PATH`. The front door here is a script that
//! writes down what it was asked. What the real one makes of a record is `ignibyte-pair`'s pin.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;

use serde_json::Value;

use crate::workflow;

/// Each client's file, and how many hooks it has.
const FILES: [(&str, usize); 2] = [(".claude/settings.json", 13), (".codex/hooks.json", 10)];

/// An error as a pin tells it.
fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// One hook: its client's file, its event and its command.
struct Hook {
    file: &'static str,
    event: String,
    command: String,
}

impl Hook {
    /// Whether it is the one that may refuse a call.
    fn is_guard(&self) -> bool {
        self.event == "PreToolUse"
    }

    /// What it asks for.
    fn word(&self) -> &'static str {
        if self.is_guard() { "guard" } else { "after" }
    }
}

/// Every hook of the golden.
fn hooks() -> Result<Vec<Hook>, String> {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("recipes/workflow/golden");
    let mut all = Vec::new();
    for (file, count) in FILES {
        let text = fs::read_to_string(golden.join(file)).map_err(said)?;
        let value: Value = serde_json::from_str(&text).map_err(said)?;
        let events = value.get("hooks").and_then(Value::as_object);
        let events = events.ok_or_else(|| format!("{file} has no hooks"))?;
        let before = all.len();
        for (event, groups) in events {
            let command = groups.pointer("/0/hooks/0/command").and_then(Value::as_str);
            all.push(Hook {
                file,
                event: event.clone(),
                command: command.ok_or("a hook has no command")?.to_owned(),
            });
        }
        if all.len() - before != count {
            return Err(format!(
                "{file} has {} hooks, not {count}",
                all.len() - before
            ));
        }
    }
    Ok(all)
}

/// A folder with an app in `app`, a decoy `ignibyte` and an `ignibyte-pair` in `path`, the front
/// door in `door`, and `started`, where each writes what it was asked.
struct Place(PathBuf);

impl Place {
    /// Makes it anew.
    fn new(name: &str) -> Result<Self, String> {
        let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("hooks")
            .join(name);
        if top.exists() {
            fs::remove_dir_all(&top).map_err(said)?;
        }
        let its = Self(top);
        for folder in ["app", "path", "door"] {
            fs::create_dir_all(its.at(folder)).map_err(said)?;
        }
        for (path, name) in [
            ("path/ignibyte", "decoy"),
            ("path/ignibyte-pair", "decoy-pair"),
            ("door/ignibyte-pair", "door"),
        ] {
            let text = format!(
                "#!/bin/sh\necho \"{name} $*\" >> '{}'\necho told\nexit ${{ANSWER:-0}}\n",
                its.at("started").display()
            );
            fs::write(its.at(path), text).map_err(said)?;
            fs::set_permissions(its.at(path), fs::Permissions::from_mode(0o755)).map_err(said)?;
        }
        // Codex's hooks ask git for the app's folder.
        workflow::git(&its.at("app"), &["init", "--quiet"])?;
        Ok(its)
    }

    /// The path `below` in it.
    fn at(&self, below: &str) -> PathBuf {
        self.0.join(below)
    }

    /// Runs `hook` with `door` as the machine's front door, and gives what it answered and what
    /// was started.
    fn run(
        &self,
        hook: &Hook,
        door: Option<&str>,
        path: &str,
        answer: &str,
    ) -> Result<(Output, String), String> {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", &hook.command])
            .current_dir(self.at("app"))
            .env_clear()
            .env("PATH", path)
            .env("CLAUDE_PROJECT_DIR", self.at("app"))
            .env("IGNIBYTE_RELEASES", "/the/releases")
            .env("ANSWER", answer)
            .stdin(Stdio::null());
        if let Some(door) = door {
            command.env("IGNIBYTE_PAIR", door);
        }
        let output = command.output().map_err(said)?;
        let started = match fs::read_to_string(self.at("started")) {
            Ok(text) => {
                fs::remove_file(self.at("started")).map_err(said)?;
                text
            }
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => return Err(said(error)),
        };
        Ok((output, started))
    }

    /// `PATH`, the decoys first.
    fn path(&self) -> String {
        format!("{}:/usr/bin:/bin", self.at("path").display())
    }

    /// The front door.
    fn door(&self) -> String {
        self.at("door/ignibyte-pair").display().to_string()
    }
}

/// Holds an answer of `hook` to its exit and to what was to be started.
fn held(
    hook: &Hook,
    case: &str,
    (output, started): &(Output, String),
    code: i32,
    due: &str,
) -> Result<(), String> {
    if output.status.code() == Some(code) && started == due {
        return Ok(());
    }
    Err(format!(
        "{} {}, {case}: expected {code} and {due:?}, found {output:?} and {started:?}",
        hook.file, hook.event
    ))
}

/// Something that has the record's name, sound or not.
type Record = (&'static str, fn(&Path) -> Result<(), String>);

/// Each of them.
const RECORDS: [Record; 5] = [
    ("a record", |app| {
        fs::create_dir(app.join(".ignibyte")).map_err(said)?;
        fs::write(app.join(".ignibyte/project.json"), "{}").map_err(said)
    }),
    ("a record that is a link to nowhere", |app| {
        fs::create_dir(app.join(".ignibyte")).map_err(said)?;
        symlink("nowhere", app.join(".ignibyte/project.json")).map_err(said)
    }),
    ("a folder that is a link to nowhere", |app| {
        symlink("nowhere", app.join(".ignibyte")).map_err(said)
    }),
    ("a folder with nothing in it", |app| {
        fs::create_dir(app.join(".ignibyte")).map_err(said)
    }),
    ("a file in the folder's place", |app| {
        fs::write(app.join(".ignibyte"), "").map_err(said)
    }),
];

#[test]
fn a_recorded_app_s_hooks_ask_the_front_door() -> Result<(), String> {
    for (at, (name, plant)) in RECORDS.iter().enumerate() {
        let place = Place::new(&format!("recorded-{at}"))?;
        plant(&place.at("app"))?;
        for hook in hooks()? {
            let due = format!("door hook {} --prefix /the/releases\n", hook.word());
            let good = place.run(&hook, Some(&place.door()), &place.path(), "0")?;
            held(&hook, name, &good, 0, &due)?;
            // The guard's refusal is 2 whatever the front door ended with; the others' is its own.
            let bad = place.run(&hook, Some(&place.door()), &place.path(), "7")?;
            let code = if hook.is_guard() { 2 } else { 7 };
            held(&hook, name, &bad, code, &due)?;
        }
    }
    Ok(())
}

#[test]
fn a_recorded_app_s_hooks_start_nothing_when_no_front_door_is_named() -> Result<(), String> {
    for (at, (name, plant)) in RECORDS.iter().enumerate() {
        let place = Place::new(&format!("unnamed-{at}"))?;
        plant(&place.at("app"))?;
        let gone = place.at("door/gone").display().to_string();
        let folder = place.at("door").display().to_string();
        let doors = [
            None,
            Some(""),
            Some("ignibyte-pair"),
            Some("./ignibyte-pair"),
            Some(&*gone),
            Some(&*folder),
        ];
        for hook in hooks()? {
            for door in doors {
                let answer = place.run(&hook, door, &place.path(), "0")?;
                let case = format!("{name}, the front door {door:?}");
                held(
                    &hook,
                    &case,
                    &answer,
                    if hook.is_guard() { 2 } else { 0 },
                    "",
                )?;
                let (output, _) = &answer;
                if output.stderr.is_empty() == hook.is_guard() || !output.stdout.is_empty() {
                    return Err(format!(
                        "{} {}, {case}: the guard alone says why: {output:?}",
                        hook.file, hook.event
                    ));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn an_app_with_no_record_asks_the_one_in_path() -> Result<(), String> {
    let place = Place::new("unrecorded")?;
    for hook in hooks()? {
        let due = format!("decoy wf {}\n", hook.word());
        let answer = place.run(&hook, Some(&place.door()), &place.path(), "0")?;
        held(&hook, "no record", &answer, 0, &due)?;
        let none = place.run(&hook, Some(&place.door()), "/usr/bin:/bin", "0")?;
        let code = if hook.is_guard() { 2 } else { 0 };
        held(&hook, "no record and no `ignibyte`", &none, code, "")?;
    }
    Ok(())
}
