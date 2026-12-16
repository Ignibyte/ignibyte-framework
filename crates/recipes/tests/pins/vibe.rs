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
    support::folder("../../trial/vibe/Overview.tsx")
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
    let draft = "export default function Sales() {\n    return (\n        <main>\n            \
                 <h1>Sales</h1>\n            <button onClick={() => alert('no')}>Go</button>\n        \
                 </main>\n    );\n}\n";
    write(&app, "vibe/Sales.tsx", draft)?;
    let fault = "vibe/Sales.tsx:5: `onClick`: a page answers no event";
    support::refused(&app, &["vibe", "check"], &[fault])?;
    support::refused(&app, &["make:page", "Sales", "--vibe"], &[fault])
}

#[test]
fn make_vibe_refuses_what_it_cannot_begin() -> Result<(), String> {
    let app = support::scratch("vibe-arguments", &golden())?;
    support::refused(
        &app,
        &["make:vibe", "Parts"],
        &["`vibe/Parts.tsx` exists, which `make:vibe Parts` would write"],
    )?;
    support::refused(
        &app,
        &["make:vibe", "parts"],
        &["`parts` is not a page's name"],
    )?;
    support::refused(
        &app,
        &["make:vibe", "Sales", "--from", "nowhere.tsx"],
        &["there is no file"],
    )?;
    support::refused(
        &app,
        &["make:page", "Sales", "--vibe"],
        &["there is no draft `vibe/Sales.tsx`"],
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
fn a_page_is_made_again_once_its_file_is_removed() -> Result<(), String> {
    let app = support::scratch("vibe-again", &golden())?;
    let page = "resources/js/pages/Parts.tsx";
    support::refused(
        &app,
        &["make:page", "Parts", "--vibe"],
        &["remove it to have the page made again from its draft"],
    )?;
    let spec = "pages/parts.page.toml";
    let before = read(&app, spec)?;
    write(&app, spec, &before.replace("/parts", "/all-parts"))?;
    support::done(&app, &["regenerate"])?;
    let draft = read(&app, "vibe/Parts.tsx")?.replace("The other.", "The second.");
    write(&app, "vibe/Parts.tsx", &draft)?;
    // What of the page holds code is a component of its own, kept until it is
    // removed as well.
    let part = "resources/js/components/app/parts-part1.tsx";
    for file in [page, part] {
        fs::remove_file(app.join(file))
            .map_err(|error| format!("cannot remove {file}: {error}"))?;
    }
    support::done(&app, &["make:page", "Parts", "--vibe"])?;
    let after = read(&app, spec)?;
    if !after.contains("path = \"/all-parts\"") {
        return Err(format!("the page's path was not kept:\n{after}"));
    }
    if after == before.replace("/parts", "/all-parts") {
        return Err("the spec has the hash of the draft as it was".to_owned());
    }
    if !read(&app, part)?.contains("The second.") {
        return Err("the page is not the draft's as it is now".to_owned());
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn a_component_that_is_kept_is_told() -> Result<(), String> {
    let app = support::scratch("vibe-kept", &golden())?;
    let component = "resources/js/components/app/week-bars.tsx";
    let page = app.join("resources/js/pages/Overview.tsx");
    let remove = |path: &Path| {
        fs::remove_file(path).map_err(|error| format!("cannot remove {}: {error}", path.display()))
    };
    let kept = format!("kept {component}; remove it to have it made again from the draft");
    remove(&page)?;
    let said = support::done(&app, &["make:page", "Overview", "--vibe"])?.stdout;
    if !said.contains(&kept) {
        return Err(format!("`{kept}` is not told: {said}"));
    }
    remove(&page)?;
    remove(&app.join(component))?;
    let said = support::done(&app, &["make:page", "Overview", "--vibe"])?.stdout;
    if said.contains(&kept) || !app.join(component).is_file() {
        return Err(format!("`{component}` was not made again: {said}"));
    }
    Ok(())
}
