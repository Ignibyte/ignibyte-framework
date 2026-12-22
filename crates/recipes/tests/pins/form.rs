//! The `form` recipe: its golden, what it refuses, and what `regenerate` does
//! with an edit of its spec.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the crud recipe's, with a form anyone may post.
fn golden() -> PathBuf {
    support::folder("recipes/form/golden")
}

/// A form anyone may post.
const FORM: &[&str] = &[
    "make:form",
    "Feedback",
    "--access",
    "anyone",
    "--field",
    "topic:enum:question,fault,idea=question",
    "--field",
    "message:text",
    "--field",
    "email:string:120:optional",
    "--field",
    "call_at:time:optional",
    "--field",
    "seen_at:datetime:optional",
    "--field",
    "reply:bool=false",
];

#[test]
fn the_form_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("form-golden", &support::folder("recipes/crud/golden"))?;
    support::done(&app, FORM)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn make_form_refuses_a_field_it_has_no_control_for() -> Result<(), String> {
    let app = support::scratch("form-refused", &golden())?;
    support::refused(
        &app,
        &[
            "make:form",
            "Other",
            "--field",
            "note:reference:Note",
            "--field",
            "data:json",
        ],
        &[
            "field `note` is a `reference`, which a form cannot take",
            "field `data` is a `json`, which a form cannot take",
        ],
    )?;
    support::refused(&app, &["make:form", "Other"], &["it has no field"])
}

#[test]
fn a_rule_added_to_a_form_reaches_its_generated_half_alone() -> Result<(), String> {
    let app = support::scratch("form-rule", &golden())?;
    support::edit(
        &app,
        "pages/feedback.page.toml",
        "message = { type = \"text\"",
        "message = { type = \"text\", lower = true",
    )?;
    let edited = support::tree(&app)?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &["stale src/forms/feedback.rs (recipe `form`)"],
    )?;
    support::done(&app, &["regenerate"])?;
    let written = support::differences(&edited, &support::tree(&app)?);
    let half =
        fs::read_to_string(app.join("src/forms/feedback.rs")).map_err(|error| error.to_string())?;
    if half.contains("lower") && !written.iter().any(|line| line.contains("handlers")) {
        Ok(())
    } else {
        Err(format!(
            "the rule did not reach the form alone: {written:#?}"
        ))
    }
}
