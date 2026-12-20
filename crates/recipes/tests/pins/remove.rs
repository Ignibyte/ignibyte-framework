//! A page let go: `regenerate` deletes what was generated for it alone, and
//! `remove:page` takes the page away whole.

use std::fs;

use crate::support;

/// The golden the pins grow a page in.
fn golden() -> std::path::PathBuf {
    support::folder("recipes/page/golden")
}

#[test]
fn regenerate_deletes_a_generated_file_no_recipe_writes_and_keeps_a_hand_one() -> Result<(), String>
{
    let app = support::scratch("remove-orphan", &golden())?;
    support::done(&app, &["make:page", "Rota"])?;
    for gone in ["pages/rota.page.toml", "src/http/handlers/rota.rs"] {
        fs::remove_file(app.join(gone)).map_err(|error| format!("{gone}: {error}"))?;
    }
    let hand = app.join("resources/views/pages/by-hand.html");
    fs::write(&hand, "<p>by hand</p>\n").map_err(|error| format!("{}: {error}", hand.display()))?;
    let template = "resources/views/pages/rota.html";
    let check = support::run(&app, &["regenerate", "--check"])?;
    if check.code != Some(1)
        || !check
            .stderr
            .contains(&format!("behind {template}: no recipe writes it now"))
    {
        return Err(format!(
            "the check does not name the template left behind: {}",
            check.stderr
        ));
    }
    let wrote = support::done(&app, &["regenerate"])?.stdout;
    if !wrote.contains(&format!("deleted {template}")) || app.join(template).exists() {
        return Err(format!(
            "regenerate does not delete the template left behind: {wrote}"
        ));
    }
    if !hand.exists() {
        return Err("regenerate deleted a file with no `@generated` header".to_owned());
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn remove_page_takes_away_everything_make_page_wrote() -> Result<(), String> {
    let app = support::scratch("remove-page", &golden())?;
    let before = support::tree(&app)?;
    support::done(&app, &["make:page", "Rota"])?;
    let said = support::done(&app, &["remove:page", "Rota"])?.stdout;
    let left = support::differences(&before, &support::tree(&app)?);
    if !left.is_empty() {
        return Err(format!(
            "removing the page left the app changed:\n  {}",
            left.join("\n  ")
        ));
    }
    if !said.contains("deleted src/http/handlers/rota.rs, which had 0 lines written by hand") {
        return Err(format!("the handler's lines by hand are not said: {said}"));
    }
    support::refused(
        &app,
        &["remove:page", "Nothing"],
        &["the app has no page of its own named `Nothing`"],
    )
}
