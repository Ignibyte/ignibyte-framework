//! The `shell` recipe: its golden, its refusals, and what `regenerate
//! --check` names once the shell exists.

use std::path::PathBuf;

use crate::support;

/// The golden of `make:shell` on the seed.
fn golden() -> PathBuf {
    support::folder("recipes/shell/golden")
}

#[test]
fn the_shell_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("shell-golden", &support::seed())?;
    support::done(&app, &["make:shell"])?;
    support::hold(&golden(), &app)
}

#[test]
fn make_shell_refuses_a_second_run() -> Result<(), String> {
    let app = support::scratch("shell-twice", &golden())?;
    support::refused(
        &app,
        &["make:shell"],
        &["resources/js/layouts/app-layout.tsx", "ignibyte regenerate"],
    )
}

#[test]
fn make_shell_refuses_a_missing_package() -> Result<(), String> {
    let app = support::scratch("shell-package", &support::seed())?;
    support::edit(&app, "package.json", "        \"cn\": \"^0.5.2\",\n", "")?;
    support::refused(
        &app,
        &["make:shell"],
        &["`package.json` lacks `cn`", "npm install cn"],
    )
}

#[test]
fn make_shell_refuses_a_missing_anchor() -> Result<(), String> {
    let app = support::scratch("shell-anchor", &support::seed())?;
    support::edit(
        &app,
        "src/routes/web.rs",
        "    route.fallback(async || laravel::abort(404));\n",
        "",
    )?;
    support::refused(
        &app,
        &["make:shell"],
        &[
            "`src/routes/web.rs` has no line holding `route.fallback(`",
            "crate::routes::shell::routes(route);",
        ],
    )
}

#[test]
fn the_dry_run_of_make_shell_writes_nothing() -> Result<(), String> {
    let app = support::scratch("shell-dry-run", &support::seed())?;
    let before = support::tree(&app)?;
    let run = support::done(&app, &["make:shell", "--dry-run"])?;
    for want in [
        "would write resources/js/layouts/app-layout.tsx",
        "would wire src/routes/web.rs",
    ] {
        if !run.stdout.contains(want) {
            return Err(format!("the dry run does not say `{want}`: {}", run.stdout));
        }
    }
    let written = support::differences(&before, &support::tree(&app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}

#[test]
fn check_names_a_drifted_shell_file_and_a_removed_wire() -> Result<(), String> {
    let app = support::scratch("shell-check", &golden())?;
    support::done(&app, &["regenerate", "--check"])?;
    // Planted: a library component edited by hand, a wire removed, and a
    // region emptied.
    support::edit(
        &app,
        "resources/js/components/ui/button.tsx",
        "function Button(",
        "function Button2(",
    )?;
    support::edit(
        &app,
        "src/routes/web.rs",
        "    crate::routes::shell::routes(route);\n",
        "",
    )?;
    support::edit(&app, "src/console/mod.rs", "mod user_create;\n", "")?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &[
            "stale resources/js/components/ui/button.tsx (recipe `shell`)",
            "unwired src/routes/web.rs: it lacks `crate::routes::shell::routes(route);` (recipe `shell`)",
            "stale src/console/mod.rs (recipe `shell`)",
        ],
    )
}

#[test]
fn a_wire_the_app_moved_is_left_where_it_is() -> Result<(), String> {
    let app = support::scratch("shell-moved", &golden())?;
    support::edit(
        &app,
        "src/routes/web.rs",
        "    route.get(\"/\", welcome::show);\n\n    crate::routes::shell::routes(route);\n",
        "    crate::routes::shell::routes(route);\n    route.get(\"/\", welcome::show);\n\n",
    )?;
    let moved = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    let written = support::differences(&moved, &support::tree(&app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}

#[test]
fn an_app_without_the_shell_is_not_given_one_by_regenerate() -> Result<(), String> {
    let app = support::scratch("shell-absent", &support::seed())?;
    let before = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    let written = support::differences(&before, &support::tree(&app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}
