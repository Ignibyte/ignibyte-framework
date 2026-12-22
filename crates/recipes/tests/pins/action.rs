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

/// One on a row that asks for three members of the staff: one held to a role,
/// one that may be left out held to two, and one held to none.
const GIVE: &[&str] = &[
    "make:action",
    "GiveAsset",
    "--about",
    "An asset is given to a member of the shift.",
    "--on",
    "Asset",
    "--access",
    "admin",
    "--write",
    "Asset",
    "--field",
    "to:reference:User",
    "--field",
    "witness:reference:User:optional",
    "--field",
    "second:reference:User:optional",
];

/// The roles its members are held to.
const HELD: &str = "\n[only.to]\nfield = \"role\"\nis = [\"shift-lead\"]\nsays = \"They do not \
                    lead a shift.\"\n\n[only.witness]\nfield = \"role\"\nis = [\"admin\", \
                    \"shift-lead\"]\nsays = \"They cannot witness it.\"\n";

/// Its spec.
const GIVEN: &str = "actions/give_asset.action.toml";

/// The half of the action `HAND` makes.
const HAND_HALF: &str = "src/actions/half/hand_over.rs";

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

#[test]
fn a_member_held_to_roles_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("action-named", &support::folder("recipes/role/golden"))?;
    support::done(&app, &["regenerate"])?;
    let members = [
        "make:members",
        "Staff",
        "--access",
        "admin",
        "--at",
        "2026_12_17_095900",
    ];
    support::done(&app, &members)?;
    support::done(&app, ASSET)?;
    support::done(&app, &["make:crud", "Asset"])?;
    let mut given = GIVE.to_vec();
    given.extend(["--at", "2026_12_17_100100"]);
    support::done(&app, &given)?;
    say(&app, GIVEN, HELD)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&support::folder("recipes/action/named"), &app)
}

#[test]
fn a_member_is_held_to_roles_of_the_app() -> Result<(), String> {
    const ROLES: &str = "is = [\"shift-lead\"]";
    let app = support::scratch("action-named-refused", &golden())?;
    support::done(&app, GIVE)?;
    say(&app, GIVEN, HELD)?;
    support::done(&app, &["regenerate"])?;
    let another = [
        "make:action",
        "Others",
        "--about",
        "Another.",
        "--path",
        "/others",
        "--write",
        "Asset",
    ];
    for (from, to, wanted) in [
        (
            ROLES,
            "is = [\"boss\"]",
            "`[only.to]` names `boss`, which is no role of the app; it has `admin`, `shift-lead`",
        ),
        (
            ROLES,
            "is = [\"shift-lead\", \"shift-lead\"]",
            "`[only.to]` names `shift-lead` twice",
        ),
        (
            ROLES,
            "is = [\"user\"]",
            "`[only.to]` names `user`, which is no role of the app",
        ),
        (ROLES, "is = []", "`[only.to]` has no role in `is`"),
        (
            "[only.to]\nfield = \"role\"",
            "[only.to]\nfield = \"name\"",
            "`[only.to]` is by `name`, and a member of the staff is held by `role` alone",
        ),
        (
            "says = \"They do not lead a shift.\"",
            "says = \" \"",
            "`[only.to]` does not say in `says`, on one line, why another row will not do",
        ),
    ] {
        support::edit(&app, GIVEN, from, to)?;
        for command in [["regenerate"].as_slice(), another.as_slice()] {
            support::refused(&app, command, &[GIVEN, wanted])?;
        }
        support::edit(&app, GIVEN, to, from)?;
    }
    // A role that is taken away later is no role of the app either.
    support::done(
        &app,
        &["make:role", "night-lead", "--about", "Leads the night."],
    )?;
    support::edit(&app, GIVEN, ROLES, "is = [\"night-lead\"]")?;
    support::done(&app, &["regenerate"])?;
    let role = "roles/night-lead.role.toml";
    fs::remove_file(app.join(role)).map_err(|error| format!("{role}: {error}"))?;
    support::refused(
        &app,
        &["regenerate"],
        &["`[only.to]` names `night-lead`, which is no role of the app"],
    )
}

#[test]
fn holding_a_member_to_roles_leaves_the_app_its_files() -> Result<(), String> {
    let app = support::scratch("action-named-later", &golden())?;
    say(&app, "src/actions/hand_over.rs", "// Ours.\n")?;
    support::edit(
        &app,
        "pages/actions/hand_over.page.toml",
        "title = \"Hand over\"",
        "title = \"Ours\"",
    )?;
    support::done(&app, &["regenerate"])?;
    let before = support::tree(&app)?;
    say(
        &app,
        HANDED,
        "\n[only.to]\nfield = \"role\"\nis = [\"shift-lead\"]\nsays = \"No.\"\n",
    )?;
    support::done(&app, &["regenerate"])?;
    let after = support::tree(&app)?;
    let changed: Vec<&String> = after
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path)
        .collect();
    if changed != [HANDED, HAND_HALF] || before.len() != after.len() {
        return Err(format!(
            "the spec and its half alone may change, and these did: {changed:?}"
        ));
    }
    // With no members page there is no one turned off to leave out.
    let half = read(&app, HAND_HALF)?;
    if half.contains("deactivated_at") || !half.contains("roles::may(TO_ROLES, &row)") {
        return Err(format!(
            "{HAND_HALF} must hold the member to roles, and to nothing the app has not"
        ));
    }
    Ok(())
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
        &["`[only.to]` is by `state`, and a member of the staff is held by `role` alone"],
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
