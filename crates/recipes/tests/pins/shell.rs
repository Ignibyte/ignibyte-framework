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
        &["src/console/user_create.rs", "ignibyte regenerate"],
    )
}

#[test]
fn make_shell_refuses_a_missing_anchor() -> Result<(), String> {
    let app = support::scratch("shell-anchor", &support::seed())?;
    support::edit(
        &app,
        "src/app.rs",
        "with_middleware(|middleware, _|",
        "with_middleware(|stack, _|",
    )?;
    support::refused(
        &app,
        &["make:shell"],
        &[
            "`src/app.rs` has no line holding `.with_middleware(|middleware, _| {`",
            "middleware.prepend(crate::http::middleware::content_security_policy);",
        ],
    )
}

#[test]
fn the_dry_run_of_make_shell_writes_nothing() -> Result<(), String> {
    let app = support::scratch("shell-dry-run", &support::seed())?;
    let before = support::tree(&app)?;
    let run = support::done(&app, &["make:shell", "--dry-run"])?;
    for want in [
        "would write src/console/user_create.rs",
        "would wire src/app.rs",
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
    // Planted: a generated file edited by hand, a wire removed, and a
    // region emptied.
    support::edit(
        &app,
        "src/http/middleware/csp.rs",
        "default-src 'self'",
        "default-src *",
    )?;
    support::edit(
        &app,
        "src/app.rs",
        "            middleware.prepend(crate::http::middleware::content_security_policy);\n",
        "",
    )?;
    support::edit(&app, "src/console/mod.rs", "mod user_create;\n", "")?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &[
            "stale src/http/middleware/csp.rs (recipe `shell`)",
            "unwired src/app.rs: it lacks `middleware.prepend(crate::http::middleware::content_security_policy);` (recipe `shell`)",
            "stale src/console/mod.rs (recipe `shell`)",
        ],
    )
}

#[test]
fn a_wire_the_app_moved_is_left_where_it_is() -> Result<(), String> {
    let app = support::scratch("shell-moved", &golden())?;
    support::edit(
        &app,
        "src/app.rs",
        "            middleware.prepend(crate::http::middleware::content_security_policy);\n            middleware.web(|web| {\n                web.append(example_middleware);\n            });\n",
        "            middleware.web(|web| {\n                web.append(example_middleware);\n            });\n            middleware.prepend(crate::http::middleware::content_security_policy);\n",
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
