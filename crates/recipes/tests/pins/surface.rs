//! `ignibyte surface`: the document it writes from an app's routes,
//! commands and pages, what `--check` names, and its refusal of an app
//! that is not built.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The script that stands in for the app's binary.
fn binary() -> String {
    support::folder("tests/pins/fixtures/surface/app.sh")
        .to_string_lossy()
        .into_owned()
}

/// The document the command writes for the page golden and [`binary`].
fn golden() -> PathBuf {
    support::folder("tests/pins/fixtures/surface/surface.jsonl")
}

#[test]
fn the_surface_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("surface-golden", &support::folder("recipes/page/golden"))?;
    support::done(&app, &["surface", "--bin", &binary()])?;
    let found = fs::read_to_string(app.join("surface.jsonl"))
        .map_err(|error| format!("cannot read surface.jsonl: {error}"))?;
    if std::env::var("IGNIBYTE_GOLDEN").as_deref() == Ok("write") {
        return fs::write(golden(), found).map_err(|error| error.to_string());
    }
    let wanted = fs::read_to_string(golden())
        .map_err(|error| format!("cannot read the golden: {error}; `just goldens` writes it"))?;
    if wanted != found {
        return Err(format!(
            "{} is not what `ignibyte surface` writes; `just goldens` rewrites it, and the diff \
             is the review",
            golden().display()
        ));
    }
    support::done(&app, &["surface", "--check", "--bin", &binary()]).map(|_| ())
}

#[test]
fn the_check_names_the_line_that_is_behind() -> Result<(), String> {
    let app = support::scratch("surface-check", &support::folder("recipes/page/golden"))?;
    support::refused(
        &app,
        &["surface", "--check", "--bin", &binary()],
        &["`surface.jsonl` is missing", "ignibyte surface"],
    )?;
    support::done(&app, &["surface", "--bin", &binary()])?;
    // Planted: a page the committed surface does not have.
    fs::write(app.join("resources/js/pages/Extra.tsx"), "")
        .map_err(|error| format!("cannot plant the page: {error}"))?;
    support::refused(
        &app,
        &["surface", "--check", "--bin", &binary()],
        &[
            "`surface.jsonl` is behind the app at line",
            "the app gives `{\"kind\":\"page\",\"component\":\"Extra\"",
        ],
    )
}

#[test]
fn the_surface_refuses_an_app_that_is_not_built() -> Result<(), String> {
    let app = support::scratch("surface-unbuilt", &support::folder("recipes/page/golden"))?;
    fs::write(app.join("Cargo.toml"), "[package]\nname = \"app\"\n")
        .map_err(|error| format!("cannot write the manifest: {error}"))?;
    support::refused(
        &app,
        &["surface"],
        &["`target/debug/app` is not built", "--bin"],
    )
}
