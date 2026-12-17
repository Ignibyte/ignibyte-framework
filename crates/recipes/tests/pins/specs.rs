//! The `spec` recipe: its golden, what it refuses, and that a record follows
//! the model only while its spec is open.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::product;
use crate::support;

/// The command that writes the golden's spec.
const COMMAND: [&str; 14] = [
    "make:spec",
    "clear-the-list",
    "--intent",
    "A finished task leaves the list.",
    "--capability",
    "finish-task",
    "--recipe",
    "make:service TaskList",
    "--out",
    "The digest mail.",
    "--answer",
    "see=the user whose task it is",
    "--assume",
    "delete=nothing refers to a task",
];

/// The spec, in the app.
const SPEC: &str = "specs/clear-the-list.spec.toml";

/// Its record.
const RECORD: &str = "specs/clear-the-list.spec.jsonl";

/// The golden: the product's, with a spec of one of its capabilities.
fn golden() -> PathBuf {
    support::folder("recipes/spec/golden")
}

/// The text of `file` in `app`.
fn text(app: &Path, file: &str) -> Result<String, String> {
    fs::read_to_string(app.join(file)).map_err(|error| format!("{file}: {error}"))
}

#[test]
fn the_spec_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("spec-golden", &product::golden())?;
    support::done(&app, &COMMAND)?;
    support::hold(&golden(), &app)
}

#[test]
fn a_spec_is_refused_what_the_app_does_not_have() -> Result<(), String> {
    let app = support::scratch("spec-refused", &product::golden())?;
    let cases: [(&[&str], &[&str]); 8] = [
        (
            &["--capability", "finish-task", "--answer", "color=red"],
            &["`color` is no question a spec is asked", "`see`"],
        ),
        (
            &["--capability", "finish-task", "--assume", "everyone"],
            &["`everyone` is no answer"],
        ),
        (
            &[
                "--capability",
                "finish-task",
                "--answer",
                "see=a",
                "--assume",
                "see=b",
            ],
            &["the question `see` is answered twice"],
        ),
        (
            &["--capability", "share-task"],
            &["the product model has no capability `share-task`"],
        ),
        (
            &["--capability", "finish-task", "--recipe", "make:nothing X"],
            &["`make:nothing X` is not a recipe's command"],
        ),
        (
            &["--capability", "finish-task", "--capability", "finish-task"],
            &["the capability `finish-task` is given twice"],
        ),
        (&[], &["names the `capabilities` it is for"]),
        (
            &["--capability", "finish-task", "--out", " "],
            &["each `out` is one line"],
        ),
    ];
    for (given, reasons) in cases {
        let mut command = vec!["make:spec", "one", "--intent", "x"];
        command.extend(given);
        support::refused(&app, &command, reasons)?;
    }
    fs::remove_file(app.join("product/rules/own-tasks.toml")).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &[
            "make:spec",
            "one",
            "--intent",
            "x",
            "--capability",
            "finish-task",
        ],
        &["keeps the rule `own-tasks`, which the product model does not have"],
    )?;
    if app.join("specs").exists() {
        return Err("a refused spec must write nothing".to_owned());
    }
    let bare = support::scratch("spec-no-product", &support::seed())?;
    support::refused(
        &bare,
        &["make:spec", "one", "--intent", "x", "--capability", "a-b"],
        &["ignibyte make:product"],
    )
}

#[test]
fn a_change_with_no_rows_is_asked_nothing_of_them() -> Result<(), String> {
    let app = support::scratch("spec-rowless", &product::golden())?;
    let make = |name: &str, capability: &str| {
        support::done(
            &app,
            &[
                "make:spec",
                name,
                "--intent",
                "x",
                "--capability",
                capability,
            ],
        )?;
        text(&app, &format!("specs/{name}.spec.toml"))
    };
    let of_rows = make("of-rows", "finish-task")?;
    if !of_rows.contains("[answers.delete]") {
        return Err(format!(
            "a change of rows must be asked who deletes them:\n{of_rows}"
        ));
    }
    // `send-digest` uses a command and a job.
    let rowless = make("rowless", "send-digest")?;
    let asked: Vec<&str> = rowless
        .lines()
        .filter(|line| line.starts_with("[answers."))
        .collect();
    if asked == ["[answers.see]", "[answers.change]"] {
        Ok(())
    } else {
        Err(format!("a change with no rows was asked {asked:?}"))
    }
}

#[test]
fn a_requirement_is_held_by_a_check() -> Result<(), String> {
    let app = support::scratch("spec-requirement", &golden())?;
    let held = text(&app, SPEC)?;
    let one = |held_by: &str| {
        format!(
            "{held}\n[[requirement]]\nid = \"no-raw-query\"\nwhen = \"the list is read\"\nshall = \
             \"it is read through the model\"\nheld_by = \"{held_by}\"\n"
        )
    };
    let file = app.join(SPEC);
    fs::write(&file, one("a person")).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate"],
        &["held by `a person`, which is no check", "`check:data`"],
    )?;
    fs::write(&file, one("check:data")).map_err(|error| error.to_string())?;
    support::done(&app, &["regenerate"])?;
    let record = text(&app, RECORD)?;
    if record.contains("\"id\":\"no-raw-query\"") && record.contains("\"held_by\":\"check:data\"") {
        Ok(())
    } else {
        Err(format!("the record must hold the requirement: {record}"))
    }
}

#[test]
fn a_record_follows_the_model_until_its_spec_is_done() -> Result<(), String> {
    let app = support::scratch("spec-done", &golden())?;
    let model = "product/capabilities/finish-task.toml";
    let first = text(&app, RECORD)?;
    support::edit(&app, model, "\"delete it\"", "\"take it away\"")?;
    support::refused(&app, &["regenerate", "--check"], &[RECORD])?;
    support::done(&app, &["regenerate"])?;
    let second = text(&app, RECORD)?;
    let (Some(before), Some(after)) = (first.lines().next(), second.lines().next()) else {
        return Err("a record must have a first line".to_owned());
    };
    if before == after || !second.contains("take it away") {
        return Err(format!(
            "an open spec's record must follow the model: {second}"
        ));
    }

    support::edit(&app, SPEC, "state = \"open\"", "state = \"done\"")?;
    support::edit(&app, model, "\"take it away\"", "\"drop it\"")?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    if text(&app, RECORD)? != second {
        return Err("a done spec's record must stay as it was".to_owned());
    }

    // The file edited, the text replaced, what replaces it, and the reason.
    let cases = [
        (
            RECORD,
            "take it away",
            "drop it",
            "its record is not what its hash was taken of",
        ),
        (
            SPEC,
            "leaves the list",
            "leaves",
            "it no longer says what its record does",
        ),
    ];
    for (file, from, to, reason) in cases {
        support::edit(&app, file, from, to)?;
        support::refused(&app, &["regenerate", "--check"], &[SPEC, reason])?;
        support::edit(&app, file, to, from)?;
    }
    fs::remove_file(app.join(RECORD)).map_err(|error| format!("{RECORD}: {error}"))?;
    support::refused(&app, &["regenerate"], &[SPEC, "its record is missing"])
}
