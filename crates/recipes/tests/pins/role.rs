//! The `role` recipe and what names a role: the golden of an app with roles
//! and shared rows, and what each refuses.

use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The golden: the seed with the shell, two roles, and two entities whose rows
/// are the business's.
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

/// What two roles alone may open.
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
    "--read",
    "admin,shift-lead",
    "--at",
    "2026_12_16_100200",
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
        &[
            &["make:shell"],
            ROLES[0],
            ROLES[1],
            NOTICE,
            INCIDENT,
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
fn a_field_for_some_roles_is_refused_where_it_would_tell_the_others() -> Result<(), String> {
    let app = support::scratch("role-field", &golden())?;
    let spec = "entities/incident.entity.toml";
    let cost = "cost = { type = \"decimal\", read = [\"admin\"], precision = 10, scale = 2, optional = true }";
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
    let index = "
[[index]]
fields = [\"insurer\"]
unique = true
";
    std::fs::write(&path, format!("{text}{index}")).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate"],
        &["the refusal of a row would tell who may not see it what another row has"],
    )?;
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
    )
}
