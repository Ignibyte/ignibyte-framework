//! The scenarios that move the clock: the golden of a model that has one, and what
//! `ignibyte scenarios` starts for which, seen by programs that stand for cargo, npm,
//! Playwright and the app, and write down how each was called.

use std::env;
use std::fs;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use crate::product;
use crate::support;
use crate::support::Run;

/// The capability that gets such a scenario.
const CAPABILITY: &str = "product/capabilities/finish-task.toml";

/// The scenario.
const LATE: &str = "\n[[scenario]]\nid = \"late\"\nkind = \"edge\"\nstarts = \"a task is due today\"\n\
                    steps = [\"let a day go by\"]\noutcome = \"the task is late\"\nclock = true\n";

/// Stands for each program a run starts: it writes down its name, its arguments and the
/// folder of the clock it was given, and builds the clock's program by copying itself. As
/// Playwright, it empties the folder its output goes to and leaves its spec's name there,
/// fails when `PIN_FAILS` is among its arguments, and with `PIN_WAITS` among them waits to
/// be interrupted, and takes a moment to end. It then reports each spec it was given, as
/// often as it was asked for it, or what `report.json` of the app says instead. As in
/// Playwright's own report, a test is at the place of the helper that calls `test`, and its
/// spec is the file around it.
const STANDS: &str = r#"#!/bin/sh
name=${0##*/}
report() {
    [ -n "$PLAYWRIGHT_JSON_OUTPUT_FILE" ] || return 0
    [ ! -f report.json ] || { cp report.json "$PLAYWRIGHT_JSON_OUTPUT_FILE"; return; }
    status=$1 times=1 before='' specs=''
    shift
    for one; do
        case "$before $one" in
            --repeat-each*) times=$one ;;
            --config*) ;;
            *" tests/product/"*) specs="$specs $one" ;;
        esac
        before=$one
    done
    ran="{\"results\":[{\"status\":\"$status\"}]}" tests=''
    while [ "$times" -gt 0 ]; do tests="$tests${tests:+,}$ran"; times=$((times - 1)); done
    find ${specs:-tests/product} -name '*.spec.ts' | {
        all=''
        while read -r spec; do
            name=${spec#tests/product/}
            all="$all${all:+,}{\"file\":\"$name\",\"specs\":[{\"title\":\"${name%.spec.ts}\",\"file\":\"scenario.ts\",\"tests\":[$tests]}]}"
        done
        echo "{\"suites\":[$all]}"
    } | sed 's#//*#/#g' > "$PLAYWRIGHT_JSON_OUTPUT_FILE"
}
echo "$name $* | ${SCENARIO_CLOCK%/*}" >> calls.log
case "$*" in
    *--target-dir*) cp "$0" target/debug/ignibyte-clock; exit ;;
    *--output*)
        for one; do
            [ "$last" = --output ] && left=$one
            last=$one
        done
        rm -rf "$left"; mkdir -p "$left"; echo "$last" > "$left/spec" ;;
esac
case "$*" in
    *"$PIN_WAITS"*)
        trap 'sleep 0.5; echo "stopped" >> calls.log; exit 130' INT
        echo "waiting" >> calls.log
        while :; do sleep 0.1; done ;;
    *"$PIN_FAILS"*) echo "the browser says why"; report failed "$@"; exit 1 ;;
esac
report passed "$@"
"#;

/// How long a run has to come to where it waits.
const PATIENCE: Duration = Duration::from_secs(60);

/// How Playwright is started.
const PLAYWRIGHT: &str = "npx --no-install playwright test --config tests/product";

/// The product's golden, in a folder named `name`, with [`LATE`] in its model.
fn late(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &product::golden())?;
    let file = app.join(CAPABILITY);
    let held = fs::read_to_string(&file).map_err(|error| format!("{CAPABILITY}: {error}"))?;
    fs::write(&file, held + LATE).map_err(|error| format!("{CAPABILITY}: {error}"))?;
    support::done(&app, &["regenerate"])?;
    Ok(app)
}

#[test]
fn a_scenario_with_a_clock_matches_its_golden_and_leaves_with_it() -> Result<(), String> {
    let app = late("clock-golden")?;
    support::hold(&support::folder("recipes/product/clock"), &app)?;
    support::edit(&app, CAPABILITY, LATE, "")?;
    let said = support::done(&app, &["regenerate"])?.stdout;
    if app.join("tests/product/clock.ts").exists() {
        return Err(format!(
            "with no scenario that moves the clock, its helper must go: {said}"
        ));
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn the_record_of_a_spec_says_nothing_of_a_clock() -> Result<(), String> {
    let app = support::scratch("clock-record", &support::folder("recipes/spec/golden"))?;
    let before = support::tree(&app.join("specs"))?;
    let capabilities = support::tree(&app.join("product/capabilities"))?;
    for (name, bytes) in &capabilities {
        let text = String::from_utf8_lossy(bytes).into_owned() + "clock = true\n";
        let file = app.join("product/capabilities").join(name);
        fs::write(&file, text).map_err(|error| format!("{name}: {error}"))?;
    }
    support::done(&app, &["regenerate"])?;
    let changed = support::differences(&before, &support::tree(&app.join("specs"))?);
    if changed.is_empty() && app.join("tests/product/clock.ts").is_file() {
        Ok(())
    } else {
        Err(format!("a clock must change no spec's record: {changed:?}"))
    }
}

/// Puts what stands for each program into `app`, which is then the package `shop`.
fn stand(app: &Path) -> Result<(), String> {
    let said = |error: std::io::Error| format!("cannot stand in: {error}");
    fs::write(app.join("Cargo.toml"), "[package]\nname = \"shop\"\n").map_err(said)?;
    for file in ["bin/cargo", "bin/npm", "bin/npx", "target/debug/shop"] {
        let path = app.join(file);
        fs::create_dir_all(path.parent().unwrap_or(app)).map_err(said)?;
        fs::write(&path, STANDS).map_err(said)?;
        fs::set_permissions(&path, Permissions::from_mode(0o755)).map_err(said)?;
    }
    Ok(())
}

/// `ignibyte scenarios` with `arguments` in `app`, from a shell that has a clock of its
/// own, where what has `fails` in its arguments fails and what has `waits` waits.
fn scenarios(app: &Path, arguments: &[&str], fails: &str, waits: &str) -> Command {
    let path = env::var("PATH").unwrap_or_default();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ignibyte"));
    command
        .arg("scenarios")
        .args(arguments)
        .current_dir(app)
        .env_remove("DATABASE_URL")
        .env_remove("CARGO_TARGET_DIR")
        .env(
            "SCENARIO_DATABASE_URL",
            "postgres://127.0.0.1/shop_scenarios",
        )
        .env("SCENARIO_CLOCK", "inherited/clock")
        .env("PIN_FAILS", fails)
        .env("PIN_WAITS", waits)
        .env("PATH", format!("{}:{path}", app.join("bin").display()));
    command
}

/// Runs [`scenarios`] where nothing waits: what it said, and each start of Playwright and
/// of the clock's build, in order.
fn started(app: &Path, arguments: &[&str], fails: &str) -> Result<(Run, Vec<String>), String> {
    let log = app.join("calls.log");
    fs::write(&log, "").map_err(|error| format!("calls.log: {error}"))?;
    let output = scenarios(app, arguments, fails, "nothing")
        .output()
        .map_err(|error| format!("cannot run ignibyte: {error}"))?;
    let calls = fs::read_to_string(&log).map_err(|error| format!("calls.log: {error}"))?;
    if calls.contains("inherited") {
        return Err(format!("a clock was taken from the shell: {calls}"));
    }
    let calls = calls
        .lines()
        .filter(|line| line.starts_with("npx") || line.contains("--target-dir"))
        .map(|line| {
            let line = line.replace(PLAYWRIGHT, "play");
            if line.starts_with("cargo") {
                "build".to_owned()
            } else {
                line
            }
        })
        .collect();
    let run = Run {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    };
    Ok((run, calls))
}

/// What Playwright is started with for the `nth` round of [`LATE`].
fn round(nth: usize) -> String {
    format!(
        "play --reporter=list,json --output target/clock/results/finish-task/late/{nth} \
         tests/product/finish-task/late.spec.ts | target/clock/socket"
    )
}

/// The specs with no clock, as Playwright is given them.
const LIST: &str = "tests/product/finish-task/from-the-list.spec.ts";
const DIGEST: &str = "tests/product/send-digest/send-digest.spec.ts";

#[test]
fn each_scenario_with_a_clock_runs_in_a_round_of_its_own() -> Result<(), String> {
    let app = late("clock-rounds")?;
    stand(&app)?;
    let build = "build".to_owned();
    let cases: [(&[&str], Vec<String>, usize); 5] = [
        (
            &[],
            vec![
                build.clone(),
                format!("play --reporter=list,json {LIST} {DIGEST} | "),
                round(1),
            ],
            3,
        ),
        (
            &["send-digest"],
            vec!["play --reporter=list,json tests/product/send-digest/ | ".to_owned()],
            1,
        ),
        (&["finish-task/late"], vec![build.clone(), round(1)], 1),
        (
            &["finish-task"],
            vec![
                build.clone(),
                format!("play --reporter=list,json {LIST} | "),
                round(1),
            ],
            2,
        ),
        (
            &[
                "finish-task/late",
                "send-digest",
                "finish-task/late",
                "--repeat",
                "2",
            ],
            vec![
                build.clone(),
                format!("play --reporter=list,json --repeat-each 2 {DIGEST} | "),
                round(1),
                round(2),
            ],
            4,
        ),
    ];
    for (arguments, wanted, passed) in cases {
        let (run, calls) = started(&app, arguments, "nothing")?;
        let is_told = run
            .stdout
            .contains(&format!("ignibyte scenarios: {passed} passed"));
        if calls != wanted || run.code != Some(0) || !is_told {
            return Err(format!(
                "`scenarios {}` must start {wanted:#?} and say {passed} passed; it started \
                 {calls:#?} and said {}{}",
                arguments.join(" "),
                run.stdout,
                run.stderr
            ));
        }
        if app.join("target/clock/socket").exists() {
            return Err("a round must leave no socket".to_owned());
        }
    }
    Ok(())
}

#[test]
fn a_run_that_fails_is_told_after_every_other_has_run() -> Result<(), String> {
    let app = late("clock-failures")?;
    stand(&app)?;
    let cases = [
        ("from-the-list", "the scenarios with no clock: "),
        ("late/1", "finish-task/late, time 1 of 2: "),
    ];
    for (fails, named) in cases {
        let (run, calls) = started(&app, &["--repeat", "2"], fails)?;
        let is_told = run.stderr.contains(named)
            && run.stderr.matches("failed (").count() == 1
            && run.stdout.contains("the browser says why");
        if calls.last() != Some(&round(2)) || run.code != Some(1) || !is_told {
            return Err(format!(
                "with `{fails}` failing, the last round must still run, and the command exit 1 \
                 and name `{named}`: {calls:#?} {}{}",
                run.stdout, run.stderr
            ));
        }
        if app.join("target/clock/socket").exists() {
            return Err("a round that fails must leave no socket".to_owned());
        }
    }
    Ok(())
}

#[test]
fn a_model_with_no_clock_starts_what_it_always_did() -> Result<(), String> {
    let app = support::scratch("clock-none", &product::golden())?;
    stand(&app)?;
    let cases: [(&[&str], String); 4] = [
        (&[], "play --reporter=list,json | ".to_owned()),
        (
            &["--repeat", "3"],
            "play --reporter=list,json --repeat-each 3 | ".to_owned(),
        ),
        (
            &["send-digest", "finish-task"],
            "play --reporter=list,json tests/product/send-digest/ tests/product/finish-task/ | "
                .to_owned(),
        ),
        (
            &["finish-task/from-the-list"],
            format!("play --reporter=list,json {LIST} | "),
        ),
    ];
    for (arguments, wanted) in cases {
        let (run, calls) = started(&app, arguments, "nothing")?;
        if calls != [wanted.as_str()] || run.code != Some(0) || app.join("target/clock").exists() {
            return Err(format!(
                "a model with no clock must start {wanted} alone, and leave no `target/clock`: \
                 {calls:#?} {}",
                run.stderr
            ));
        }
    }
    Ok(())
}

/// What the runner reports of one spec that was asked for twice, though it ends well, and
/// whether each run of it is told and passed.
const REPORTS: [(&str, bool); 6] = [
    (
        r#"[{"results":[{"status":"passed"}]},{"results":[{"status":"passed"}]}]"#,
        true,
    ),
    // Tried again, and its last word is that it passed.
    (
        r#"[{"results":[{"status":"failed"},{"status":"passed"}]},{"results":[{"status":"passed"}]}]"#,
        true,
    ),
    (r#"[{"results":[{"status":"passed"}]}]"#, false),
    (
        r#"[{"results":[{"status":"passed"}]},{"results":[]}]"#,
        false,
    ),
    (
        r#"[{"results":[{"status":"passed"}]},{"results":[{"status":"skipped"}]}]"#,
        false,
    ),
    ("[]", false),
];

#[test]
fn a_run_that_is_not_told_whole_did_not_pass() -> Result<(), String> {
    let app = support::scratch("clock-told", &product::golden())?;
    stand(&app)?;
    let asked = ["finish-task/from-the-list", "--repeat", "2"];
    for (tests, is_whole) in REPORTS {
        let report = format!(
            r#"{{"suites":[{{"file":"finish-task/from-the-list.spec.ts","specs":[{{"title":"finish-task/from-the-list","file":"scenario.ts","tests":{tests}}}]}}]}}"#
        );
        fs::write(app.join("report.json"), report).map_err(|error| error.to_string())?;
        let (run, _) = started(&app, &asked, "nothing")?;
        let is_told = if is_whole {
            run.code == Some(0) && run.stdout.contains("2 passed")
        } else {
            run.code == Some(1) && run.stderr.contains("is not reported to have run each time")
        };
        if !is_told {
            return Err(format!(
                "{tests}: {:?} {}{}",
                run.code, run.stdout, run.stderr
            ));
        }
    }
    Ok(())
}

/// A scenario of `id` that moves the clock, as a capability's file has it.
fn moving(id: &str) -> String {
    LATE.replace("id = \"late\"", &format!("id = \"{id}\""))
}

#[test]
fn two_scenarios_whose_names_join_alike_keep_what_each_left() -> Result<(), String> {
    let app = late("clock-names")?;
    support::edit(&app, CAPABILITY, LATE, &moving("late-today"))?;
    let other = "product/capabilities/finish-task-late.toml";
    let text = format!(
        "name = \"finish-task-late\"\nabout = \"Take a task off the list late.\"\nactor = \"user\"\n\
         uses = [\"entity:Task\"]\nrules = []\n{}",
        moving("today").replace("edge", "primary")
    );
    fs::write(app.join(other), text).map_err(|error| format!("{other}: {error}"))?;
    support::done(&app, &["regenerate"])?;
    stand(&app)?;
    let names = ["finish-task/late-today", "finish-task-late/today"];
    let (run, _) = started(
        &app,
        &[&names[..], &["--repeat", "2"]].concat(),
        "/results/",
    )?;
    if run.code != Some(1) || run.stderr.matches("failed (").count() != 4 {
        return Err(format!("each of the four rounds must fail: {}", run.stderr));
    }
    for name in names {
        for nth in 1..=2 {
            let left = format!("target/clock/results/{name}/{nth}/spec");
            let spec = fs::read_to_string(app.join(&left)).unwrap_or_default();
            if spec.trim_end() != format!("tests/product/{name}.spec.ts") {
                return Err(format!(
                    "`{left}` must be what `{name}` left when it failed: `{spec}`"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn a_run_told_to_stop_ends_once_its_browser_has() -> Result<(), String> {
    let app = late("clock-stopped")?;
    stand(&app)?;
    let log = app.join("calls.log");
    for (signal, number) in [("INT", 2), ("TERM", 15)] {
        fs::write(&log, "").map_err(|error| format!("calls.log: {error}"))?;
        let mut child = scenarios(
            &app,
            &["finish-task/late", "--repeat", "2"],
            "nothing",
            "late/1",
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot run ignibyte: {error}"))?;
        let began = Instant::now();
        let read = || fs::read_to_string(&log).unwrap_or_default();
        while !read().contains("waiting") && began.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(20));
        }
        // To that one process, and not to its group.
        let sent = Command::new("sh")
            .args(["-c", "kill -s \"$1\" \"$2\"", "sh", signal])
            .arg(child.id().to_string())
            .status();
        let ended = child
            .wait()
            .map_err(|error| format!("cannot wait: {error}"))?;
        let calls = read();
        let is_stopped = calls.trim_end().ends_with("\nstopped") && !calls.contains("late/2");
        if !sent.is_ok_and(|sent| sent.success()) || ended.signal() != Some(number) || !is_stopped {
            return Err(format!(
                "a run sent {signal} must end by it, once its browser has stopped, and start no \
                 other round: {ended}, {calls}"
            ));
        }
    }
    Ok(())
}
