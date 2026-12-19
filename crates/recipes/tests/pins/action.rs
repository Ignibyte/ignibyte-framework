//! The `action` recipe: the golden of an app with one action on a row and one at a
//! path of its own, what an action is refused for, and what becomes of the app when
//! one is changed or taken away.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// What the actions write besides the role's entities: something that is in use, in
/// repair or retired.
const ASSET: &[&str] = &[
    "make:entity",
    "Asset",
    "--field",
    "name:string:80",
    "--field",
    "state:enum:in_use,in_repair,retired:app=in_use",
    "--field",
    "keeper:reference:User:optional",
    "--read",
    "user",
    "--write",
    "admin,shift-lead",
    "--unique",
    "name",
    "--about",
    "Something the shift works with.",
    "--at",
    "2026_12_17_100000",
];

/// An action on a row that asks for nothing: a button.
const RETIRE: &[&str] = &[
    "make:action",
    "RetireAsset",
    "--about",
    "An asset is taken out of use for good.",
    "--on",
    "Asset",
    "--access",
    "admin",
    "--write",
    "Asset",
    "--at",
    "2026_12_17_100100",
];

/// One at its own path, which writes two entities and reads a third.
const FAULT: &[&str] = &[
    "make:action",
    "ReportFault",
    "--about",
    "A fault is reported, and the asset goes to repair.",
    "--write",
    "Incident",
    "--write",
    "Asset",
    "--access",
    "admin,shift-lead",
    "--field",
    "asset:reference:Asset",
    "--field",
    "notice:reference:Notice:optional",
    "--field",
    "what:string:120",
    "--field",
    "urgency:enum:low,high=low",
];

/// One on a row that asks for a member of the staff, says its own words, and is
/// held to the rows that name its user by `MINE`.
const HAND: &[&str] = &[
    "make:action",
    "HandOver",
    "--about",
    "An asset is handed to another member of the shift.",
    "--on",
    "Asset",
    "--access",
    "admin,shift-lead",
    "--write",
    "Asset",
    "--field",
    "to:reference:User",
    "--done",
    "Handed over.",
];

/// The rows a user may hand over: those that name them, or any for an admin.
const MINE: &str = "\n[mine]\nfield = \"keeper\"\nany = [\"admin\"]\nsays = \"It is another's \
                    to hand over.\"\n";

/// The spec of the one held to them.
const HANDED: &str = "actions/hand_over.action.toml";

/// The rows each is for, as an app then writes them in the specs.
const WHEN: &str = "\n[when]\nfield = \"state\"\nis = [\"in_use\", \"in_repair\"]\nsays = \"It is \
                    retired already.\"\n";

/// The same of the reference.
const ONLY: &str = "\n[only.asset]\nfield = \"state\"\nis = [\"in_use\"]\nsays = \"It is not in \
                    use.\"\n";

/// The spec of the one on a row.
const SPEC: &str = "actions/retire_asset.action.toml";

/// The spec of the other.
const OTHER: &str = "actions/report_fault.action.toml";

/// The golden: the role's, with an entity and two actions.
fn golden() -> PathBuf {
    support::folder("recipes/action/golden")
}

/// The text of `path` in `app`.
fn read(app: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(app.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

/// Puts `text` after what `path` of `app` holds.
fn say(app: &Path, path: &str, text: &str) -> Result<(), String> {
    let held = read(app, path)?;
    fs::write(app.join(path), held + text).map_err(|error| format!("{path}: {error}"))
}

#[test]
fn the_action_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("action-golden", &support::folder("recipes/role/golden"))?;
    // The role's golden may be a moment behind, as `just goldens` writes this
    // one first.
    support::done(&app, &["regenerate"])?;
    support::done(&app, ASSET)?;
    support::done(&app, &["make:crud", "Asset"])?;
    support::done(&app, RETIRE)?;
    support::done(&app, FAULT)?;
    support::done(&app, HAND)?;
    say(&app, HANDED, MINE)?;
    support::edit(
        &app,
        SPEC,
        "writes = [\"Asset\"]\n",
        "writes = [\"Asset\"]\nis_destructive = true\n",
    )?;
    say(&app, SPEC, WHEN)?;
    say(&app, OTHER, ONLY)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// `FAULT` as another action, with `changes` in place of some of its words.
fn other(changes: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    FAULT
        .iter()
        .map(|word| match changes.iter().find(|(from, _)| from == word) {
            Some((_, to)) => to,
            None if *word == "ReportFault" => "Others",
            None => word,
        })
        .collect()
}

#[test]
fn an_action_that_cannot_be_is_refused() -> Result<(), String> {
    let app = support::scratch("action-refused", &golden())?;
    for (changes, wanted) in [
        (
            [("Incident", "Invoice"), ("", "")],
            "`writes`: `Invoice` is no entity of the app",
        ),
        (
            [("Incident", "Asset"), ("", "")],
            "`writes` names `Asset` twice",
        ),
        (
            [("admin,shift-lead", "boss"), ("", "")],
            "`access` names `boss`, which is no role of the app",
        ),
        (
            [
                (
                    "notice:reference:Notice:optional",
                    "incident:reference:Incident",
                ),
                ("admin,shift-lead", "user"),
            ],
            "shows a row of `Incident`, which [\"admin\", \"shift-lead\"] may read",
        ),
        (
            [("what:string:120", "once:string:120"), ("", "")],
            "field `once` has a name the recipe's own code uses",
        ),
        (
            [("what:string:120", "what:json"), ("", "")],
            "field `what` is a `json`, which no form has a control for",
        ),
        (
            [("ReportFault", "Posts"), ("", "")],
            "`Posts` names a file or a path that is not the action's",
        ),
    ] {
        support::refused(&app, &other(&changes), &[wanted])?;
    }
    let at = |path: &'static str| {
        let mut command = other(&[]);
        command.extend(["--path", path]);
        command
    };
    for (path, wanted) in [
        ("/assets/fault", "is under `/assets`, an entity's table"),
        ("/upkeep", "the path `/upkeep` is pages/upkeep.page.toml's"),
        (
            "/report-fault",
            "the path `/report-fault` is actions/report_fault.action.toml's",
        ),
        ("/faults/{id}", "with no parameter"),
    ] {
        support::refused(&app, &at(path), &[wanted])?;
    }
    let on = |entity: &'static str, who: &'static str| {
        RETIRE
            .iter()
            .map(|word| match *word {
                "RetireAsset" => "Others",
                "Asset" => entity,
                "admin" => who,
                word => word,
            })
            .collect::<Vec<&str>>()
    };
    support::refused(
        &app,
        &on("Asset", "anyone"),
        &["it is for anyone, and `Asset` has no `[public]`, whose rows alone anyone may see"],
    )?;
    support::refused(
        &app,
        &on("Incident", "user"),
        &["shows a row of `Incident`"],
    )?;
    if app.join("actions/others.action.toml").exists() {
        return Err("a refused action must write nothing".to_owned());
    }
    // What is written in the spec is held too, and a page cannot take its path.
    support::edit(&app, SPEC, "\"in_repair\"]", "\"lost\"]")?;
    support::refused(
        &app,
        &["regenerate"],
        &["`[when]` is `state = lost`, which is none of the `values` of `Asset`"],
    )?;
    support::edit(&app, SPEC, "\"lost\"]", "\"in_repair\"]")?;
    support::refused(
        &app,
        &["make:page", "Faults", "--path", "/report-fault"],
        &["the path `/report-fault` is actions/report_fault.action.toml's"],
    )?;
    whose_rows_are_held(&app)
}

/// What a member of the staff and `[mine]` are refused for, in `app`, the golden's
/// copy, and in an app with no role.
fn whose_rows_are_held(app: &Path) -> Result<(), String> {
    support::refused(
        app,
        &other(&[
            ("notice:reference:Notice:optional", "who:reference:User"),
            ("admin,shift-lead", "anyone"),
        ]),
        &["field `who` is a member of the staff, whose names an action for anyone would show"],
    )?;
    for (from, to, wanted) in [
        (
            "field = \"keeper\"",
            "field = \"name\"",
            "`[mine]` is by `name`, which is no `reference` to `User` of `Asset`",
        ),
        (
            "any = [\"admin\"]",
            "any = [\"boss\"]",
            "`[mine]` names `boss` in `any`, which is no role of the app",
        ),
    ] {
        support::edit(app, HANDED, from, to)?;
        support::refused(app, &["regenerate"], &[wanted])?;
        support::edit(app, HANDED, to, from)?;
    }
    say(
        app,
        HANDED,
        "\n[only.to]\nfield = \"state\"\nis = [\"in_use\"]\nsays = \"No.\"\n",
    )?;
    support::refused(
        app,
        &["regenerate"],
        &["`[only.to]` is of a member of the staff, whom the body refuses with `invalid!`"],
    )?;
    let roleless = support::scratch("action-roleless", &support::folder("recipes/crud/golden"))?;
    support::refused(
        &roleless,
        &[
            "make:action",
            "PassTask",
            "--about",
            "A task is passed on.",
            "--on",
            "Task",
            "--write",
            "Task",
            "--field",
            "to:reference:User",
        ],
        &["a user with a role, and the app has no role"],
    )
}

#[test]
fn an_action_is_where_its_spec_says() -> Result<(), String> {
    const PAGE: &str = "resources/views/pages/assets/show.html";
    const BODY: &str = "src/actions/retire_asset.rs";
    let app = support::scratch("action-moved", &golden())?;
    if !read(&app, PAGE)?.contains("{{ row_actions(row=row) }}") {
        return Err("the row's page does not offer the action on it".to_owned());
    }
    // The body is the app's, whatever the spec says after.
    say(&app, BODY, "// Ours.\n")?;
    support::edit(&app, SPEC, "label = \"Retire asset\"", "label = \"Scrap\"")?;
    support::done(&app, &["regenerate"])?;
    if !read(&app, BODY)?.ends_with("// Ours.\n") {
        return Err("`regenerate` must leave the body alone".to_owned());
    }
    if !read(&app, "src/actions/half/retire_asset.rs")?.contains("label: \"Scrap\"") {
        return Err("the button must say what the spec does".to_owned());
    }
    // With the actions gone, the row's page is as it was before them.
    for path in [
        SPEC,
        OTHER,
        BODY,
        "src/actions/report_fault.rs",
        "pages/actions/report_fault.page.toml",
        HANDED,
        "src/actions/hand_over.rs",
        "pages/actions/hand_over.page.toml",
    ] {
        fs::remove_file(app.join(path)).map_err(|error| format!("{path}: {error}"))?;
    }
    support::done(&app, &["regenerate"])?;
    if read(&app, PAGE)?.contains("row_actions") {
        return Err("the row's page offers an action there is none of".to_owned());
    }
    support::done(&app, &["regenerate", "--check"]).map(drop)
}
