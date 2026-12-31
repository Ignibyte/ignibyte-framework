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
fn a_new_app_names_each_loose_engine_package_as_the_trial_has_it() -> Result<(), String> {
    let read = |path: &str| {
        fs::read_to_string(support::folder(path)).map_err(|error| format!("{path}: {error}"))
    };
    let parse = |path: &str| -> Result<toml::Table, String> {
        read(path)?
            .parse()
            .map_err(|error| format!("{path}: {error}"))
    };
    let app = parse("recipes/app/golden/Cargo.toml")?;
    let lock = parse("../../trial/Cargo.lock")?;
    let named = app.get("dependencies").and_then(toml::Value::as_table);
    let packages = lock.get("package").and_then(toml::Value::as_array);
    // Those the framework asks for by its own exact version follow it; the rest would float.
    let text = |its: &toml::Value, name: &str| its.get(name)?.as_str().map(str::to_owned);
    let framework = packages
        .into_iter()
        .flatten()
        .find(|one| text(one, "name").as_deref() == Some("laravel-rust"))
        .and_then(|one| text(one, "version"));
    for one in packages.into_iter().flatten() {
        let (Some(name), Some(version)) = (text(one, "name"), text(one, "version")) else {
            return Err("a package of `trial/Cargo.lock` has no name or no version".to_owned());
        };
        let is_loose = name.starts_with("laravel-") && Some(&version) != framework.as_ref();
        let is = named
            .and_then(|named| named.get(&name))
            .and_then(toml::Value::as_str);
        if is_loose && is != Some(format!("={version}").as_str()) {
            return Err(format!(
                "the trial has `{name}` {version}, and a new app names it {is:?}; write \
                 `{name} = \"={version}\"` in `recipes/app/recipe.toml`, or a new app cannot be \
                 recorded once a newer one is published"
            ));
        }
    }
    Ok(())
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

#[test]
fn an_older_app_is_moved_to_the_framework() -> Result<(), String> {
    let home = starter("app-moved")?;
    support::done(
        &home,
        &["new", "shop", "--starter", "starter", "--no-install"],
    )?;
    let app = home.join("shop");
    support::done(&app, &["make:module", "Library"])?;
    let manifests = ["Cargo.toml", "modules/library/Cargo.toml"];
    let version = version_of(&app, "Cargo.toml")?;
    for older in ["0.3.0", "0.4.0"] {
        for path in manifests {
            let (now, then) = (format!("\"={version}\""), format!("\"={older}\""));
            support::edit(&app, path, &now, &then)?;
        }
        support::refused(
            &app,
            &["regenerate", "--check"],
            &["stale Cargo.toml", "stale modules/library/Cargo.toml"],
        )?;
        let run = support::done(&app, &["regenerate"])?;
        if !run.stdout.contains("docs/upgrade.md") {
            return Err(format!(
                "the move from {older} does not say what is left: {}",
                run.stdout
            ));
        }
        for path in manifests {
            let found = version_of(&app, path)?;
            if found != version {
                return Err(format!("{path} asks for {found}, not {version}"));
            }
        }
        support::done(&app, &["regenerate", "--check"])?;
    }
    // Planted: an app a newer `ignibyte` made, and one that asks loosely.
    for (planted, reason) in [
        ("\"=99.0.0\"", "use the newer `ignibyte`"),
        ("\"0.3\"", "ask for it exactly"),
    ] {
        support::edit(&app, "Cargo.toml", &format!("\"={version}\""), planted)?;
        support::refused(&app, &["regenerate"], &["`Cargo.toml`", reason])?;
        support::edit(&app, "Cargo.toml", planted, &format!("\"={version}\""))?;
    }
    Ok(())
}

/// The version of the framework the manifest `path` of `app` asks for.
fn version_of(app: &Path, path: &str) -> Result<String, String> {
    let text =
        fs::read_to_string(app.join(path)).map_err(|error| format!("read {path}: {error}"))?;
    text.lines()
        .find(|line| line.starts_with("laravel-rust = "))
        .and_then(|line| line.split_once("\"="))
        .and_then(|(_, after)| after.split_once('"'))
        .map(|(version, _)| version.to_owned())
        .ok_or_else(|| format!("{path} asks for no exact framework"))
}
