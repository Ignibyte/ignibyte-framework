//! The `page` recipe: its golden, its refusals, and what `regenerate
//! --check` names when a page's seam is gone or its spec is edited.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the seed with the shell, a page for a signed-in user and a
/// page for anyone.
fn golden() -> PathBuf {
    support::folder("recipes/page/golden")
}

#[test]
fn the_page_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("page-golden", &support::seed())?;
    support::done(&app, &["make:shell"])?;
    support::done(&app, &["make:page", "Reports"])?;
    support::done(
        &app,
        &[
            "make:page",
            "AboutUs",
            "--access",
            "anyone",
            "--label",
            "About us",
        ],
    )?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn make_page_refuses_an_app_without_the_shell() -> Result<(), String> {
    let app = support::scratch("page-no-shell", &support::seed())?;
    support::refused(
        &app,
        &["make:page", "Reports"],
        &["the app has no shell", "ignibyte make:shell"],
    )
}

#[test]
fn make_page_refuses_what_is_not_a_page() -> Result<(), String> {
    let app = support::scratch("page-arguments", &golden())?;
    support::refused(
        &app,
        &["make:page", "sales"],
        &["`sales` is not a page's name"],
    )?;
    support::refused(
        &app,
        &["make:page", "Sales", "--path", "/sales/{id}"],
        &["the path `/sales/{id}` is not one a page has"],
    )?;
    support::refused(
        &app,
        &["make:page", "Sales", "--label", "<b>Sales</b>"],
        &["the label `<b>Sales</b>` is not one"],
    )?;
    support::refused(
        &app,
        &["make:page", "Sales", "--access", "admin"],
        &["--access admin", "`user` or `anyone`"],
    )
}

#[test]
fn make_page_refuses_a_path_that_is_taken() -> Result<(), String> {
    let app = support::scratch("page-path", &golden())?;
    support::refused(
        &app,
        &["make:page", "Figures", "--path", "/reports"],
        &["pages/figures.page.toml: the path `/reports` is pages/reports.page.toml's"],
    )?;
    support::refused(
        &app,
        &["make:page", "Mine", "--path", "/account"],
        &["the path `/account` is the shell's"],
    )?;
    let app = support::scratch("page-table", &support::folder("recipes/crud/golden"))?;
    support::refused(
        &app,
        &["make:page", "Mine", "--path", "/notes/mine"],
        &["the path `/notes/mine` is under `/notes`, an entity's table"],
    )
}

#[test]
fn make_page_refuses_a_file_that_exists() -> Result<(), String> {
    let app = support::scratch("page-exists", &golden())?;
    support::refused(
        &app,
        &["make:page", "Reports"],
        &["`pages/reports.page.toml` exists"],
    )?;
    support::refused(
        &app,
        &["make:page", "Auth"],
        &["`src/http/handlers/auth.rs` exists"],
    )?;
    support::refused(
        &app,
        &["make:page", "Error"],
        &["`resources/js/pages/Error.tsx` exists"],
    )
}

#[test]
fn check_names_a_page_seam_that_is_gone_and_an_edited_spec() -> Result<(), String> {
    let app = support::scratch("page-check", &golden())?;
    // Planted: the React page deleted, and the spec's path edited.
    fs::remove_file(app.join("resources/js/pages/Reports.tsx"))
        .map_err(|error| format!("cannot remove the page: {error}"))?;
    support::edit(
        &app,
        "pages/reports.page.toml",
        "path = \"/reports\"",
        "path = \"/figures\"",
    )?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &[
            "missing resources/js/pages/Reports.tsx (recipe `page`)",
            "stale src/routes/pages.rs (recipe `page`)",
        ],
    )?;
    support::done(&app, &["regenerate"])?;
    let routes = fs::read_to_string(app.join("src/routes/pages.rs"))
        .map_err(|error| format!("cannot read the routes: {error}"))?;
    if routes.contains("route.get(\"/figures\", reports::show);") {
        support::done(&app, &["regenerate", "--check"]).map(|_| ())
    } else {
        Err(format!("`regenerate` did not move the route: {routes}"))
    }
}

#[test]
fn a_page_seam_the_app_edited_is_left_as_it_is() -> Result<(), String> {
    let app = support::scratch("page-seam", &golden())?;
    support::edit(
        &app,
        "resources/js/pages/Reports.tsx",
        "Nothing is here yet.",
        "Sales by month.",
    )?;
    support::edit(
        &app,
        "src/http/handlers/reports.rs",
        "/// The page.",
        "/// The reports page.",
    )?;
    let edited = support::tree(&app)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::done(&app, &["regenerate"])?;
    let written = support::differences(&edited, &support::tree(&app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}

#[test]
fn regenerate_refuses_a_page_spec_that_is_not_one() -> Result<(), String> {
    let app = support::scratch("page-spec", &golden())?;
    support::edit(
        &app,
        "pages/reports.page.toml",
        "access = \"user\"",
        "access = \"admin\"",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &["a spec is refused", "pages/reports.page.toml:"],
    )
}
