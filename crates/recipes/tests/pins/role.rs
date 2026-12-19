//! The `role` recipe and what names a role: the golden of an app with roles,
//! a crud of shared rows, and a page and a list for some roles; what each
//! refuses; and what the trace says of a role nobody is told to have.

use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The golden: the seed with the shell, two roles, an entity whose rows are
/// the business's, its crud, and a list and a page for some roles.
fn golden() -> PathBuf {
    support::folder("recipes/role/golden")
}

/// The app's two roles. The first writes the column's migration.
const ROLES: [&[&str]; 2] = [
    &[
        "make:role",
        "admin",
        "--about",
        "Runs the place, and may do everything.",
        "--at",
        "2026_12_16_100000",
    ],
    &[
        "make:role",
        "shift-lead",
        "--about",
        "Answers for a shift, and tells the others what changed.",
    ],
];

/// What every signed-in user may read, some write and one delete.
const NOTICE: &[&str] = &[
    "make:entity",
    "Notice",
    "--field",
    "title:string:120",
    "--field",
    "body:text:optional",
    "--field",
    "urgent:bool=false",
    "--read",
    "user",
    "--write",
    "admin,shift-lead",
    "--delete",
    "admin",
    "--about",
    "What everyone on the shift must know.",
    "--at",
    "2026_12_16_100100",
];

/// What two roles alone may open, and the member of the staff who reported it.
const INCIDENT: &[&str] = &[
    "make:entity",
    "Incident",
    "--field",
    "title:string:120",
    "--field",
    "notice:reference:Notice:optional",
    "--field",
    "cost:decimal:10,2:optional:read(admin)",
    "--field",
    "cause:reference:Notice:optional:read(admin)",
    "--field",
    "insurer:string:60:optional:read(admin)",
    "--field",
    "reported_by:reference:User:optional",
    "--read",
    "admin,shift-lead",
    "--at",
    "2026_12_16_100200",
];

/// A list for the roles that may read its entity.
const LIST: &[&str] = &[
    "make:list",
    "RecentIncidents",
    "--entity",
    "Incident",
    "--access",
    "admin",
];

/// One for both roles, of fields that one of them alone may see.
const COSTS: &[&str] = &[
    "make:list",
    "IncidentCosts",
    "--entity",
    "Incident",
    "--access",
    "admin,shift-lead",
    "--column",
    "title",
    "--column",
    "cost",
    "--column",
    "cause",
    "--column",
    "reported_by",
    "--filter",
    "cost",
    "--filter",
    "reported_by",
    "--filter",
    "cause",
    "--filter",
    "insurer",
    "--sort",
    "title",
    "--sort",
    "cost",
    "--total",
    "count",
    "--total",
    "sum:cost",
];

/// A page for one role.
const PAGE: &[&str] = &["make:page", "Upkeep", "--access", "admin"];

/// A form for one role.
const FORM: &[&str] = &[
    "make:form",
    "Handover",
    "--access",
    "shift-lead",
    "--field",
    "summary:text",
];

/// Runs each of `commands` in `app`.
fn all(app: &Path, commands: &[&[&str]]) -> Result<(), String> {
    for command in commands {
        support::done(app, command)?;
    }
    Ok(())
}

#[test]
fn the_role_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("role-golden", &support::seed())?;
    all(
        &app,
        &[&["make:shell"], ROLES[0], ROLES[1], NOTICE, INCIDENT],
    )?;
    all(
        &app,
        &[
            &["make:crud", "Notice"],
            &["make:crud", "Incident"],
            LIST,
            COSTS,
            PAGE,
            FORM,
            &["regenerate", "--check"],
        ],
    )?;
    support::hold(&golden(), &app)
}

#[test]
fn a_role_that_cannot_be_is_refused() -> Result<(), String> {
    let app = support::scratch("role-refused", &golden())?;
    let make = |name| ["make:role", name, "--about", "Is refused."];
    support::refused(&app, &make("Admin"), &["`Admin` is no role's name"])?;
    support::refused(
        &app,
        &make("user"),
        &["what a spec calls someone of any role"],
    )?;
    support::refused(&app, &make("admin"), &["`roles/admin.role.toml` exists"])?;
    let bare = support::scratch("role-shell", &support::seed())?;
    support::refused(&bare, &make("admin"), &["the app has no shell"])
}

#[test]
fn an_access_that_is_not_one_is_refused() -> Result<(), String> {
    let app = support::scratch("role-access", &golden())?;
    let spec = "entities/incident.entity.toml";
    let read = "read = [\"admin\", \"shift-lead\"]";
    for (to, wanted) in [
        (
            "read = [\"admin\", \"shift-lead\", \"boss\"]",
            "`access.read` names `boss`, which is no role of the app; it has `admin`, \
             `shift-lead`, and `ignibyte make:role boss --about …` makes it",
        ),
        (
            "read = []",
            "`access.write` is [\"admin\", \"shift-lead\"], and `access.read` is []",
        ),
        (
            "read = \"anyone\"",
            "a crud's pages are for who is signed in",
        ),
        ("read = [\"admin\"]", "who may write a row may read it"),
        ("read = \"admin\"", "as `[\"admin\"]`"),
    ] {
        support::edit(&app, spec, read, to)?;
        support::refused(&app, &["regenerate"], &[wanted])?;
        support::edit(&app, spec, to, read)?;
    }
    support::edit(
        &app,
        spec,
        "table = \"incidents\"\n",
        "table = \"incidents\"\nowner = \"notice\"\n",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &["it has an `owner` and an `[access]`"],
    )?;
    support::refused(
        &support::scratch("role-none", &support::folder("recipes/crud/golden"))?,
        &["make:page", "Upkeep", "--access", "admin"],
        &["`access` names `admin`, which is no role of the app; `ignibyte make:role admin"],
    )
}

#[test]
fn a_list_is_open_to_no_one_its_entity_is_not() -> Result<(), String> {
    let app = support::scratch("role-list", &golden())?;
    let list = |who| {
        [
            "make:list",
            "Others",
            "--entity",
            "Incident",
            "--access",
            who,
        ]
    };
    support::refused(
        &app,
        &list("user"),
        &["the page would show its rows to others"],
    )?;
    // For anyone, a list shows what the entity's `[public]` names, and it has none.
    support::refused(&app, &list("anyone"), &["`Incident` has no `[public]`"])?;
    support::done(&app, &list("shift-lead")).map(|_| ())
}

#[test]
fn a_reference_shows_no_row_its_reader_may_not_read() -> Result<(), String> {
    let app = support::scratch("role-reference", &golden())?;
    support::edit(
        &app,
        "entities/notice.entity.toml",
        "read = \"user\"",
        "read = [\"admin\", \"shift-lead\"]",
    )?;
    support::done(&app, &["regenerate"])?;
    support::edit(
        &app,
        "entities/incident.entity.toml",
        "read = [\"admin\", \"shift-lead\"]",
        "read = \"user\"",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &["its field `notice` shows a row of `Notice` by name"],
    )
}

#[test]
fn a_reference_to_a_member_is_refused_where_it_cannot_be() -> Result<(), String> {
    let bare = support::scratch("role-member-bare", &support::folder("recipes/crud/golden"))?;
    support::done(
        &bare,
        &[
            "make:entity",
            "Shift",
            "--field",
            "name:string:40",
            "--field",
            "lead:reference:User:optional",
            "--read",
            "user",
            "--write",
            "user",
            "--delete",
            "user",
        ],
    )?;
    support::refused(
        &bare,
        &["make:crud", "Shift"],
        &[
            "field `lead` refers to a member of the staff, a user with a role, and the app has no role",
        ],
    )?;
    let app = support::scratch("role-member", &golden())?;
    support::refused(
        &app,
        &[
            "make:action",
            "Assign",
            "--about",
            "Is refused.",
            "--path",
            "/assign",
            "--access",
            "anyone",
            "--write",
            "Incident",
            "--field",
            "to:reference:User",
        ],
        &["field `to` is a member of the staff, whose names an action for anyone would show"],
    )
}

#[test]
fn a_module_has_no_rows_by_role() -> Result<(), String> {
    let app = support::scratch("role-module", &support::folder("recipes/module/golden"))?;
    support::done(&app, ROLES[0])?;
    support::done(
        &app,
        &[
            "make:entity",
            "Shelf",
            "--module",
            "library",
            "--field",
            "name:string:40",
            "--read",
            "admin",
        ],
    )?;
    support::refused(
        &app,
        &["make:crud", "Shelf"],
        &["the module `library` knows a user by id and not by role"],
    )
}

#[test]
fn a_module_is_declared_in_order_whichever_recipe_is_run_first() -> Result<(), String> {
    let app = support::scratch("role-order", &golden())?;
    support::done(
        &app,
        &["make:notification", "Told", "--about", "Something changed."],
    )?;
    let text =
        std::fs::read_to_string(app.join("src/lib.rs")).map_err(|error| error.to_string())?;
    let found: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("notifications") || line.contains("mod ro"))
        .collect();
    if found
        == [
            "pub mod notifications;",
            "pub mod roles;",
            "pub mod routes;",
        ]
    {
        Ok(())
    } else {
        Err(format!("rustfmt would move one of {found:?} in src/lib.rs"))
    }
}

#[test]
fn a_role_goes_once_no_spec_names_it() -> Result<(), String> {
    let app = support::scratch("role-gone", &golden())?;
    let role = app.join("roles/shift-lead.role.toml");
    std::fs::remove_file(&role).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate"],
        &["names `shift-lead`, which is no role"],
    )?;
    for path in [
        "entities/incident.entity.toml",
        "entities/notice.entity.toml",
        "pages/incident_costs.page.toml",
    ] {
        support::edit(&app, path, ", \"shift-lead\"]", "]")?;
    }
    support::edit(&app, "pages/handover.page.toml", "shift-lead", "admin")?;
    support::done(&app, &["regenerate"])?;
    let text = support::tree(&app)?
        .remove("src/roles/mod.rs")
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    if text.contains("ShiftLead") || !text.contains("Admin") {
        return Err(format!(
            "`Role` still has the role, or lost another:\n{text}"
        ));
    }
    Ok(())
}

#[test]
fn a_field_for_some_roles_is_refused_where_it_would_tell_the_others() -> Result<(), String> {
    let app = support::scratch("role-field", &golden())?;
    let spec = "entities/incident.entity.toml";
    let cost = "cost = { type = \"decimal\", read = [\"admin\"], precision = 10, scale = 2, optional = true }";
    let list = "\n[list]\ncolumns = [\"title\"]\norder = \"title\"\nper_page = 20\n";
    for (to, wanted) in [
        (
            "cost = { type = \"decimal\", read = [\"admin\"], precision = 10, scale = 2 }",
            "field `cost` has `read = [\"admin\"]` and is required, and `access.write` is \
             [\"admin\", \"shift-lead\"]: who may not see it could make no row",
        ),
        (
            "cost = { type = \"decimal\", read = [\"boss\"], precision = 10, scale = 2, optional = true }",
            "who may not read a row sees no field of it",
        ),
        (
            "cost = { type = \"decimal\", read = \"user\", precision = 10, scale = 2, optional = true }",
            "who may not read a row sees no field of it",
        ),
    ] {
        support::edit(&app, spec, cost, to)?;
        support::refused(&app, &["regenerate"], &[wanted])?;
        support::edit(&app, spec, to, cost)?;
    }
    let path = app.join(spec);
    let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    for (added, wanted) in [
        (
            list.replace("order = \"title\"", "search = [\"title\", \"insurer\"]"),
            "the searched field `insurer` is for some roles alone",
        ),
        (
            list.replace("\"title\"\n", "\"cost\"\n"),
            "the rows are in the order of `cost`, which is for some roles alone",
        ),
        (
            "\n[[index]]\nfields = [\"insurer\"]\nunique = true\n".to_owned(),
            "the refusal of a row would tell who may not see it what another row has",
        ),
    ] {
        std::fs::write(&path, format!("{text}{added}")).map_err(|error| error.to_string())?;
        support::refused(&app, &["regenerate"], &[wanted])?;
    }
    std::fs::write(&path, text).map_err(|error| error.to_string())?;
    let field = ["--field", "cost:int:optional:read(admin)"];
    let owned = [
        &[
            "make:entity",
            "Trip",
            "--field",
            "by:reference:User",
            "--owner",
            "by",
        ][..],
        &field,
    ];
    support::refused(
        &app,
        &owned.concat(),
        &["which is for an entity with an `[access]`"],
    )?;
    support::refused(
        &app,
        &[&["make:form", "Claim"][..], &field].concat(),
        &["whoever opens a form fills all of it in"],
    )
}
