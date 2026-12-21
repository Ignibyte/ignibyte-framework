//! A crud with no form for a new row: its golden, and what it serves.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the role golden's, with a lead the storefront makes and its crud.
fn golden() -> PathBuf {
    support::folder("recipes/crud/uncreated")
}

/// A lead, which admins read, edit and delete, and no one adds by hand.
const LEAD: &[&str] = &[
    "make:entity",
    "Lead",
    "--read",
    "admin",
    "--write",
    "admin",
    "--delete",
    "admin",
    "--about",
    "Someone who asked about a car.",
    "--field",
    "name:string:80",
    "--field",
    "email:string:120:email",
    "--at",
    "2026_12_23_110000",
];

/// Makes the lead with `create = false`, and its crud.
fn uncreated(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &support::folder("recipes/role/golden"))?;
    support::done(&app, LEAD)?;
    support::edit(
        &app,
        "entities/lead.entity.toml",
        "about = \"Someone who asked about a car.\"\n",
        "about = \"Someone who asked about a car.\"\ncreate = false\n",
    )?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["make:crud", "Lead"])?;
    Ok(app)
}

#[test]
fn a_crud_with_no_form_for_a_new_row_matches_its_golden() -> Result<(), String> {
    let app = uncreated("uncreated-golden")?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_crud_with_no_form_for_a_new_row_serves_neither_of_its_routes() -> Result<(), String> {
    let app = uncreated("uncreated-routes")?;
    let routes = fs::read_to_string(app.join("src/crud/mod.rs"))
        .map_err(|error| format!("cannot read src/crud/mod.rs: {error}"))?;
    let handlers = fs::read_to_string(app.join("src/http/handlers/leads.rs"))
        .map_err(|error| format!("cannot read src/http/handlers/leads.rs: {error}"))?;
    let list = fs::read_to_string(app.join("pages/leads/index.page.toml"))
        .map_err(|error| format!("cannot read pages/leads/index.page.toml: {error}"))?;
    let found: Vec<&str> = [
        ("a create route", routes.contains("/leads/create")),
        ("a store route", routes.contains("handlers::leads::store")),
        ("a create handler", handlers.contains("pub async fn create")),
        ("a store handler", handlers.contains("pub async fn store")),
        ("a \"New\" button", list.contains("/leads/create")),
        (
            "a create spec",
            app.join("pages/leads/create.page.toml").exists(),
        ),
        (
            "a create template",
            app.join("resources/views/pages/leads/create.html").exists(),
        ),
    ]
    .into_iter()
    .filter_map(|(what, there)| there.then_some(what))
    .collect();
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "a crud whose entity says `create = false` has {}; `make:crud` writes none of them",
            found.join(", ")
        ))
    }
}
