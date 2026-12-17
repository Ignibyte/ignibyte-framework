//! The `app` recipe: what `ignibyte new` makes of a starter, and that a
//! refused one leaves no folder. The fixture is the seed with the
//! starter files the recipe edits and removes, as Laravel has them; the
//! gate's `app` lane makes an app from the real starter and builds it.

use std::fs;
use std::path::{Path, PathBuf};

use crate::support;

/// The files the recipe edits, and those it and the workflow recipe write, which its golden
/// holds.
const EDITED: [&str; 19] = [
    ".agents/skills/auth-and-authorization/SKILL.md",
    ".agents/skills/testing-laravel-rust-apps/SKILL.md",
    ".agents/skills/vibe-intake/SKILL.md",
    ".agents/skills/vibe-page/SKILL.md",
    ".agents/skills/writing-laravel-rust-apps/SKILL.md",
    ".claude/settings.json",
    ".claude/skills/vibe-intake/SKILL.md",
    ".claude/skills/vibe-page/SKILL.md",
    ".codex/hooks.json",
    ".env.example",
    ".gitignore",
    "AGENTS.md",
    "Cargo.toml",
    "README.md",
    "package.json",
    "rust-toolchain.toml",
    "src/testing.rs",
    "tsconfig.json",
    "vite.config.ts",
];

/// A folder named `name` with a starter in `starter/`.
fn starter(name: &str) -> Result<PathBuf, String> {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if home.exists() {
        fs::remove_dir_all(&home).map_err(|error| format!("{}: {error}", home.display()))?;
    }
    let starter = home.join("starter");
    support::copy(&support::seed(), &starter)?;
    support::copy(&support::folder("tests/pins/fixtures/starter"), &starter)?;
    Ok(home)
}

#[test]
fn a_new_app_matches_its_golden() -> Result<(), String> {
    let home = starter("app-golden")?;
    support::done(
        &home,
        &["new", "shop", "--starter", "starter", "--no-install"],
    )?;
    let app = home.join("shop");
    // The rest of the app is the shell's golden: one recipe, one golden.
    let mut shell = support::tree(&support::folder("recipes/shell/golden"))?;
    let mut rest = support::tree(&app)?;
    let edited = home.join("edited");
    for path in EDITED {
        shell.remove(path);
        let bytes = rest
            .remove(path)
            .ok_or_else(|| format!("the new app has no {path}"))?;
        let target = edited.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&target, bytes).map_err(|error| format!("{path}: {error}"))?;
    }
    let lines = support::differences(&shell, &rest);
    if !lines.is_empty() {
        return Err(format!(
            "a new app, less the files the recipe edits, is the shell's golden; it differs:\n  {}",
            lines.join("\n  ")
        ));
    }
    support::hold(&support::folder("recipes/app/golden"), &edited)
}

#[test]
fn a_refused_app_leaves_no_folder() -> Result<(), String> {
    let home = starter("app-refused")?;
    // `refused` holds each run to writing nothing.
    for name in ["Shop", "shop!", "-shop", "2shop", "app", "match"] {
        support::refused(
            &home,
            &["new", "--starter", "starter", "--no-install", "--", name],
            &["is not an app's name"],
        )?;
    }
    support::refused(
        &home,
        &["new", "starter", "--starter", "starter", "--no-install"],
        &["`starter` exists"],
    )?;
    // The starter would hold the app, and the copy itself.
    support::refused(
        &home,
        &["new", "shop", "--starter", ".", "--no-install"],
        &["the starter", "holds the folder the app would be made in"],
    )?;
    // Planted: a starter that moved on.
    support::edit(&home, "starter/vite.config.ts", "inertia(),", "solid(),")?;
    support::refused(
        &home,
        &["new", "shop", "--starter", "starter", "--no-install"],
        &["`vite.config.ts`", "0 times, not once"],
    )?;
    // Planted: a folder that is no starter, as the one above a checkout.
    fs::remove_dir_all(home.join("starter/.agents"))
        .map_err(|error| format!("cannot take the skills out of the starter: {error}"))?;
    support::refused(
        &home,
        &["new", "shop", "--starter", "starter", "--no-install"],
        &["the starter has no `.agents/skills/inertia-frontend`"],
    )?;
    if home.join("shop").exists() {
        return Err("a refused app left its folder".to_owned());
    }
    Ok(())
}

#[test]
fn a_relative_starter_is_read_from_where_the_command_started() -> Result<(), String> {
    let home = starter("app-root")?;
    let apps = home.join("apps");
    fs::create_dir_all(&apps).map_err(|error| format!("{}: {error}", apps.display()))?;
    support::done(
        &home,
        &[
            "new",
            "shop",
            "--root",
            "apps",
            "--starter",
            "starter",
            "--no-install",
        ],
    )?;
    if apps.join("shop/Cargo.toml").is_file() {
        Ok(())
    } else {
        Err("`--root apps` did not make `apps/shop`".to_owned())
    }
}
