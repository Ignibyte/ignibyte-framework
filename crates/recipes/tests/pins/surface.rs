//! `ignibyte surface`: the document and the wiki it writes from an app's
//! routes, its commands and what the recipes made, what `--check` names,
//! and its refusal of an app that is not built; and `ignibyte find`, which
//! answers from the document.

use std::fs;
use std::path::PathBuf;

use crate::product;
use crate::support;

/// The script that stands in for the app's binary.
fn binary() -> String {
    support::folder("tests/pins/fixtures/surface/app.sh")
        .to_string_lossy()
        .into_owned()
}

/// The files the command writes for [`app`] and [`binary`].
const FILES: [&str; 2] = ["surface.jsonl", "docs/wiki.md"];

/// The golden of the file `name`.
fn golden(name: &str) -> PathBuf {
    support::folder("tests/pins/fixtures/surface").join(name.trim_start_matches("docs/"))
}

/// An app with an entity, a component, a layout, a service, a command that
/// [`binary`] lists, and a product model.
fn app(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &support::folder("recipes/list/golden"))?;
    let service = ["make:service", "Digest", "--about", "Finds what is left."];
    support::done(&app, &service)?;
    let command = ["make:command", "Pruner", "--command", "notes:prune"];
    support::done(&app, &[&command[..], &["--about", "Prunes."]].concat())?;
    for command in product::MODEL {
        support::done(&app, command)?;
    }
    Ok(app)
}

#[test]
fn the_surface_matches_its_golden() -> Result<(), String> {
    let app = app("surface-golden")?;
    support::done(&app, &["surface", "--bin", &binary()])?;
    for file in FILES {
        let golden = golden(file);
        let found = fs::read_to_string(app.join(file))
            .map_err(|error| format!("cannot read {file}: {error}"))?;
        if std::env::var("IGNIBYTE_GOLDEN").as_deref() == Ok("write") {
            fs::write(&golden, found).map_err(|error| error.to_string())?;
            continue;
        }
        let wanted = fs::read_to_string(&golden).map_err(|error| {
            format!("cannot read the golden: {error}; `just goldens` writes it")
        })?;
        if wanted != found {
            return Err(format!(
                "{} is not what `ignibyte surface` writes; `just goldens` rewrites it, and the \
                 diff is the review",
                golden.display()
            ));
        }
    }
    support::done(&app, &["surface", "--check", "--bin", &binary()]).map(|_| ())
}

#[test]
fn find_names_what_the_app_has_and_what_makes_one() -> Result<(), String> {
    let app = app("surface-find")?;
    support::refused(
        &app,
        &["find", "digest"],
        &["`surface.jsonl` is missing; `ignibyte surface` writes it"],
    )?;
    support::done(&app, &["surface", "--bin", &binary()])?;
    let cases: [(&[&str], &[&str]); 6] = [
        (
            &["find", "what LEFT"],
            &[
                "service `Digest`: Finds what is left.",
                "  src/services/digest.rs",
            ],
        ),
        (&["find", "notes", "--kind", "entity"], &["entity `Note`"]),
        (&["find", "callout"], &["component `Callout`: A short note"]),
        (
            &["find", "job:SendDigest", "--kind", "capability"],
            &["capability `send-digest`: Mail each user what is left."],
        ),
        (
            &["find", "queued job", "--kind", "recipe"],
            &["recipe `ignibyte make:job <Name>`: Make a queued job"],
        ),
        // A setting is found in the file a recipe gives the app to edit.
        (
            &["find", "theme dark"],
            &["recipe `ignibyte make:shell`: ", "  look.toml: "],
        ),
    ];
    for (command, wants) in cases {
        let printed = support::done(&app, command)?.stdout;
        for want in wants {
            if !printed.contains(want) {
                return Err(format!("{command:?} does not print `{want}`: {printed}"));
            }
        }
    }
    support::refused(
        &app,
        &["find", "digest", "--kind", "services"],
        &["`services` is not a kind: `entity`", "`service`"],
    )?;
    support::refused(
        &app,
        &["find", "zebra"],
        &["nothing in the app or the recipes has `zebra`"],
    )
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
