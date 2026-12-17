//! An icon is one of lucide's by name, wherever a spec names it, and the app
//! holds the ones it names and no other.

use std::fs;

use crate::support;

/// The icons an app has.
const ICONS: &str = "resources/views/components/ui/icons.html";

#[test]
fn an_icon_lucide_has_not_is_refused_wherever_it_is_named() -> Result<(), String> {
    let app = support::scratch("icon-refused", &support::folder("recipes/page/golden"))?;
    let before = support::tree(&app)?;
    for command in [
        vec!["make:page", "Sales", "--icon", "huose"],
        vec![
            "make:form",
            "Ask",
            "--field",
            "topic:string",
            "--icon",
            "huose",
        ],
        vec![
            "make:entity",
            "Plan",
            "--field",
            "name:string",
            "--icon",
            "huose",
        ],
    ] {
        support::refused(&app, &command, &["`huose`"])?;
    }
    let changed = support::differences(&before, &support::tree(&app)?);
    if changed.is_empty() {
        Ok(())
    } else {
        Err(format!("a refused icon changed {changed:?}"))
    }
}

#[test]
fn the_app_holds_the_icons_it_names_and_no_other() -> Result<(), String> {
    let app = support::scratch("icon-held", &support::folder("recipes/page/golden"))?;
    let held = || fs::read_to_string(app.join(ICONS)).map_err(|error| format!("{ICONS}: {error}"));
    if held()?.contains("name == \"rocket\"") {
        return Err("the golden holds `rocket`, so it shows nothing".to_owned());
    }
    support::done(&app, &["make:page", "Launch", "--icon", "rocket"])?;
    if !held()?.contains("name == \"rocket\"") {
        return Err(format!(
            "`make:page --icon rocket` did not add it:\n{}",
            held()?
        ));
    }
    support::edit(&app, "pages/launch.page.toml", "\"rocket\"", "\"anchor\"")?;
    support::done(&app, &["regenerate"])?;
    let now = held()?;
    if now.contains("name == \"rocket\"") || !now.contains("name == \"anchor\"") {
        return Err(format!("an icon no one names is still there:\n{now}"));
    }
    Ok(())
}
