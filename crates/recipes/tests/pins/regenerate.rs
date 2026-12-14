//! What `regenerate` refuses, and what `regenerate --check` names. Each
//! case plants one fault in a copy of the entity golden.

use std::fs;
use std::path::Path;

use crate::golden;
use crate::support;

/// The `Note` spec, in an app.
const NOTE_SPEC: &str = "entities/note.entity.toml";

/// Replaces `from` with `to` in the app's file `path`.
fn edit(app: &Path, path: &str, from: &str, to: &str) -> Result<(), String> {
    let file = app.join(path);
    let text = fs::read_to_string(&file).map_err(|error| format!("cannot read {path}: {error}"))?;
    if !text.contains(from) {
        return Err(format!(
            "{path} does not hold `{from}`, which the case replaces"
        ));
    }
    fs::write(&file, text.replace(from, to))
        .map_err(|error| format!("cannot write {path}: {error}"))
}

/// Runs `arguments` in `app` and holds the run to a refusal: exit 1, each
/// of `wanted` in its reason, and no file written.
fn refused(app: &Path, arguments: &[&str], wanted: &[&str]) -> Result<(), String> {
    let before = support::tree(app)?;
    let run = support::run(app, arguments)?;
    let command = arguments.join(" ");
    if run.code != Some(1) {
        return Err(format!(
            "`ignibyte {command}` exited {:?}, not 1: {}",
            run.code, run.stderr
        ));
    }
    for want in wanted {
        if !run.stderr.contains(want) {
            return Err(format!(
                "`ignibyte {command}` does not say `{want}`; it says: {}",
                run.stderr
            ));
        }
    }
    let written = support::differences(&before, &support::tree(app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "`ignibyte {command}` refused and still wrote:\n  {}",
            written.join("\n  ")
        ))
    }
}

#[test]
fn a_removed_field_is_refused_without_allow_drop() -> Result<(), String> {
    let app = support::scratch("refuse-drop", &golden::golden())?;
    edit(&app, NOTE_SPEC, "body = { type = \"text\" }\n", "")?;
    refused(
        &app,
        &["regenerate"],
        &[NOTE_SPEC, "field `body` is removed", "--allow-drop"],
    )
}

#[test]
fn a_renamed_table_is_refused() -> Result<(), String> {
    let app = support::scratch("refuse-rename", &golden::golden())?;
    edit(&app, NOTE_SPEC, "table = \"notes\"", "table = \"memos\"")?;
    refused(
        &app,
        &["regenerate"],
        &[NOTE_SPEC, "`table` is `memos`", "never renames a table"],
    )
}

#[test]
fn a_required_field_with_no_default_is_refused() -> Result<(), String> {
    let app = support::scratch("refuse-required", &golden::golden())?;
    edit(
        &app,
        NOTE_SPEC,
        "[fields]\n",
        "[fields]\nrank = { type = \"int\" }\n",
    )?;
    refused(
        &app,
        &["regenerate"],
        &[
            NOTE_SPEC,
            "field `rank` is added as required with no `default`",
        ],
    )
}

#[test]
fn a_type_that_is_not_a_widening_is_refused() -> Result<(), String> {
    let app = support::scratch("refuse-type", &golden::golden())?;
    edit(
        &app,
        NOTE_SPEC,
        "body = { type = \"text\" }",
        "body = { type = \"int\" }",
    )?;
    refused(
        &app,
        &["regenerate"],
        &[NOTE_SPEC, "field `body` changes type from `text` to `int`"],
    )
}

#[test]
fn make_refuses_names_a_model_cannot_have() -> Result<(), String> {
    let app = support::scratch("refuse-names", &support::seed())?;
    refused(
        &app,
        &[
            "make:entity",
            "Task",
            "--field",
            "type:string",
            "--field",
            "id:int",
            "--field",
            "query:text",
            "--field",
            "title:string",
            "--field",
            "title:text",
            "--field",
            "team_id:int",
            "--field",
            "team:reference:User",
        ],
        &[
            "field `title` is given twice",
            "field `team` has the column `team_id`, which is field `team_id`'s",
            "field `type` is a Rust keyword",
            "field `id` is reserved",
            "field `query` is a function `#[model]` generates",
        ],
    )
}

#[test]
fn make_refuses_an_entity_that_exists_and_a_reference_to_no_model() -> Result<(), String> {
    let app = support::scratch("refuse-exists", &golden::golden())?;
    refused(
        &app,
        &["make:entity", "Note", "--field", "title:string"],
        &[NOTE_SPEC, "already exists"],
    )?;
    refused(
        &app,
        &["make:entity", "Task", "--field", "team:reference:Team"],
        &["field `team` references `Team`", "src/models/team.rs"],
    )
}

#[test]
fn make_refuses_while_a_spec_waits_on_regenerate() -> Result<(), String> {
    let app = support::scratch("refuse-pending", &golden::golden())?;
    edit(
        &app,
        NOTE_SPEC,
        "[fields]\n",
        "[fields]\nrank = { type = \"int\", default = 0 }\n",
    )?;
    refused(
        &app,
        &["make:entity", "Task", "--field", "title:string"],
        &[
            NOTE_SPEC,
            "differs from its snapshot",
            "ignibyte regenerate",
        ],
    )
}

#[test]
fn check_passes_the_golden_and_names_each_drift() -> Result<(), String> {
    let app = support::scratch("check", &golden::golden())?;
    let clean = support::done(&app, &["regenerate", "--check"])?;
    if !clean.stdout.contains("2 entities are current") {
        return Err(format!("the clean golden's check says: {}", clean.stdout));
    }
    // Planted: a generated file edited by hand, one deleted, the app's own
    // region of `mod.rs` emptied, and a spec ahead of its snapshot.
    edit(
        &app,
        "src/models/note.rs",
        "pub title: String,",
        "pub title: String, // by hand",
    )?;
    fs::remove_file(app.join("resources/js/types/sample.ts")).map_err(|error| error.to_string())?;
    edit(&app, "src/models/mod.rs", "mod sample;\n", "")?;
    edit(
        &app,
        NOTE_SPEC,
        "[fields]\n",
        "[fields]\nrank = { type = \"int\", default = 0 }\n",
    )?;
    refused(
        &app,
        &["regenerate", "--check"],
        &[
            "stale src/models/note.rs (recipe `entity`)",
            "missing resources/js/types/sample.ts (recipe `entity`)",
            "stale src/models/mod.rs (recipe `entity`)",
            "changed entities/note.entity.toml: differs from its snapshot",
        ],
    )
}

#[test]
fn regenerate_restores_a_drifted_file_and_leaves_the_app_s_lines() -> Result<(), String> {
    let app = support::scratch("restore", &golden::golden())?;
    edit(
        &app,
        "src/models/note.rs",
        "pub title: String,",
        "pub title: String, // by hand",
    )?;
    edit(
        &app,
        "src/models/mod.rs",
        "mod user;\n",
        "mod user;\nmod by_hand;\n",
    )?;
    support::done(&app, &["regenerate"])?;
    let mut wanted = support::tree(&golden::golden())?;
    let models = fs::read(app.join("src/models/mod.rs")).map_err(|error| error.to_string())?;
    if !String::from_utf8_lossy(&models).contains("mod by_hand;\n") {
        return Err(
            "regenerate removed a line the app wrote outside the generated region".to_owned(),
        );
    }
    wanted.insert("src/models/mod.rs".to_owned(), models);
    let lines = support::differences(&wanted, &support::tree(&app)?);
    if lines.is_empty() {
        Ok(())
    } else {
        Err(lines.join("\n"))
    }
}
