//! The `vibe` recipe and a page made from a draft: the golden, what is
//! refused, and when a page is made again.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The golden: the seed with the shell, a draft begun and a draft taken in,
/// and the page made from each.
fn golden() -> PathBuf {
    support::folder("recipes/vibe/golden")
}

/// The trial's draft, which a person would have built by hand.
fn drafted() -> String {
    support::folder("../../trial/vibe/Overview.html")
        .to_string_lossy()
        .into_owned()
}

/// Writes `text` as the file `path` of `app`.
fn write(app: &Path, path: &str, text: &str) -> Result<(), String> {
    fs::write(app.join(path), text).map_err(|error| format!("cannot write {path}: {error}"))
}

/// The file `path` of `app`.
fn read(app: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(app.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

#[test]
fn the_vibe_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("vibe-golden", &support::seed())?;
    // The seed has no build of its own, whose format must leave a draft alone.
    let config = support::folder("recipes/app/golden/vite.config.ts");
    fs::copy(&config, app.join("vite.config.ts"))
        .map_err(|error| format!("cannot copy {}: {error}", config.display()))?;
    support::done(&app, &["make:shell"])?;
    support::done(&app, &["make:vibe", "Parts"])?;
    support::done(&app, &["make:vibe", "Overview", "--from", &drafted()])?;
    support::done(&app, &["vibe", "check"])?;
    support::done(&app, &["make:page", "Parts", "--vibe"])?;
    support::done(
        &app,
        &["make:page", "Overview", "--vibe", "--access", "anyone"],
    )?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_draft_that_cannot_be_rebuilt_gives_no_page() -> Result<(), String> {
    let app = support::scratch("vibe-refused", &golden())?;
    let draft = "<main>\n    <h1>Sales</h1>\n    <button onclick=\"go()\">Go</button>\n</main>\n";
    write(&app, "vibe/Sales.html", draft)?;
    let fault = "vibe/Sales.html:3: `onclick`";
    support::refused(&app, &["vibe", "check"], &[fault])?;
    support::refused(&app, &["make:page", "Sales", "--vibe"], &[fault])
}

#[test]
fn make_vibe_refuses_what_it_cannot_begin() -> Result<(), String> {
    let app = support::scratch("vibe-arguments", &golden())?;
    support::refused(
        &app,
        &["make:vibe", "Parts"],
        &["`vibe/Parts.html` exists, which `make:vibe Parts` would write"],
    )?;
    support::refused(
        &app,
        &["make:vibe", "parts"],
        &["`parts` is not a page's name"],
    )?;
    support::refused(
        &app,
        &["make:vibe", "Sales", "--from", "nowhere.html"],
        &["there is no file"],
    )?;
    support::refused(
        &app,
        &["make:page", "Sales", "--vibe"],
        &["there is no draft `vibe/Sales.html`"],
    )?;
    let config = read(&app, "vite.config.ts")?.replace(", 'vibe/**'", "");
    write(&app, "vite.config.ts", &config)?;
    support::refused(
        &app,
        &["make:vibe", "Sales"],
        &["`vite.config.ts` would judge a draft as it does the app"],
    )
}

#[test]
fn a_page_is_made_again_once_its_draft_is_changed() -> Result<(), String> {
    let app = support::scratch("vibe-again", &golden())?;
    let again = ["make:page", "Parts", "--vibe"];
    support::refused(&app, &again, &["is what this very draft makes"])?;
    let spec = "pages/parts.page.toml";
    let before = read(&app, spec)?;
    write(&app, spec, &before.replace("/parts", "/all-parts"))?;
    let draft = read(&app, "vibe/Parts.html")?.replace("The other.", "The second.");
    write(&app, "vibe/Parts.html", &draft)?;
    support::done(&app, &again)?;
    let after = read(&app, spec)?;
    if !after.contains("path = \"/all-parts\"") {
        return Err(format!("the page's path was not kept:\n{after}"));
    }
    for (file, text) in [
        (spec, after),
        (
            "resources/views/pages/parts.html",
            read(&app, "resources/views/pages/parts.html")?,
        ),
    ] {
        if !text.contains("The second.") {
            return Err(format!("`{file}` is not the draft's as it is now"));
        }
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn a_component_that_is_kept_is_told() -> Result<(), String> {
    let app = support::scratch("vibe-kept", &golden())?;
    let component = "resources/views/components/app/week-bars.html";
    let kept = format!("kept {component}; remove it to have it made again from the draft");
    let changed = |from: &str, to: &str| {
        let draft = read(&app, "vibe/Overview.html")?.replace(from, to);
        write(&app, "vibe/Overview.html", &draft)
    };
    changed("Next up", "Up next")?;
    let said = support::done(&app, &["make:page", "Overview", "--vibe"])?.stdout;
    if !said.contains(&kept) {
        return Err(format!("`{kept}` is not told: {said}"));
    }
    changed("Up next", "Soon")?;
    fs::remove_file(app.join(component))
        .map_err(|error| format!("cannot remove {component}: {error}"))?;
    let said = support::done(&app, &["make:page", "Overview", "--vibe"])?.stdout;
    if said.contains(&kept) || !app.join(component).is_file() {
        return Err(format!("`{component}` was not made again: {said}"));
    }
    Ok(())
}
