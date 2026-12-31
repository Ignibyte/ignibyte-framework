//! The `app` recipe: `ignibyte new <name>` makes an app from Laravel's
//! starter at the pin. It fetches the starter, makes the recipe's edits,
//! writes the shell and the clients' hooks, and builds.
//!
//! The starter is fetched by its hash and never embedded. An edit names
//! the exact text it replaces, so a starter the recipe does not know is
//! refused, and a refused app's folder is removed.

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::catalog::{self, Edit, Recipe, Starter};
use crate::engine::{self, Mode};
use crate::error::Error;
use crate::look::Whose;
use crate::outputs;
use crate::rules;
use crate::shell;
use crate::surface;
use crate::workflow;
use crate::workflow::FIRST;

/// What a copied checkout leaves behind: its history, its builds and its
/// secrets.
const SKIPPED: [&str; 4] = [".git", "target", "node_modules", ".env"];

/// Names cargo keeps for its own folders under `target/`, and `app`, the
/// library every app has.
const TAKEN: [&str; 5] = ["app", "build", "deps", "examples", "incremental"];

/// What `new` was given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The app's name.
    pub(crate) name: &'given str,
    /// `--starter`: a checkout to copy.
    pub(crate) starter: Option<&'given str>,
    /// Whose the app's look is.
    pub(crate) look: Whose,
    /// Whether to run npm, cargo and git; `--no-install` says not to.
    pub(crate) install: bool,
}

/// `ignibyte new`: the app, in the folder named after it under `root`.
///
/// # Errors
///
/// [`Error::Refused`] when the name is not a package's, when the folder
/// exists, when the starter cannot be fetched or lacks an edit's text, or
/// when npm, cargo or git fails; what [`shell::make`] and
/// [`surface::make`] return; and [`Error::Io`] when a file cannot be
/// copied or written. The folder is removed unless its files were all
/// written.
pub(crate) fn make(root: &Path, arguments: &Arguments<'_>) -> Result<Vec<String>, Error> {
    let name = arguments.name;
    if !is_package(name) {
        return Err(Error::Refused(format!(
            "`{name}` is not an app's name: lower-case words of letters and digits joined by `-`, \
             as `shop` or `field-notes`, and none of Rust's keywords or {}",
            TAKEN.map(|taken| format!("`{taken}`")).join(", ")
        )));
    }
    let app = root.join(name);
    if fs::symlink_metadata(&app).is_ok() {
        return Err(Error::Refused(format!(
            "`{name}` exists; `ignibyte new` makes its own folder"
        )));
    }
    let home = env::current_dir().map_err(Error::io("find the current folder"))?;
    let written = write(&app, arguments);
    let mut lines = match written {
        Ok(lines) => lines,
        Err(error) => {
            // The refusal is the answer; a folder that will not go is named
            // by the next `ignibyte new`.
            let _ = env::set_current_dir(&home);
            let _ = fs::remove_dir_all(&app);
            return Err(error);
        }
    };
    if arguments.install {
        lines.extend(install(name)?);
    }
    lines.push(format!(
        "made {name}: set DATABASE_URL in {name}/.env, then in {name}/ run `cargo run -- migrate`, \
         `npm run build` and `cargo run`. Say what it is for with `ignibyte make:product`; \
         `ignibyte check` is its gate, and is red until then"
    ));
    Ok(lines)
}

/// The app's files at `app`, which the process then works in.
fn write(app: &Path, arguments: &Arguments<'_>) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("app")?;
    match arguments.starter {
        Some(checkout) => {
            let checkout = Path::new(checkout);
            apart(checkout, app)?;
            copy(checkout, app)?;
        }
        None => fetch(starter(&recipe)?, app)?,
    }
    for path in &recipe.remove {
        let path = app.join(path);
        if fs::symlink_metadata(&path).is_err() {
            return Err(Error::Refused(format!(
                "the starter has no `{}`, so it is not the one this `ignibyte` edits; `--starter` \
                 names a checkout of it at `{}`",
                path.strip_prefix(app).unwrap_or(&path).display(),
                starter(&recipe)?.hash
            )));
        }
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        removed.map_err(Error::io(format!("remove {}", path.display())))?;
    }
    let mut lines = Vec::new();
    let given = [
        ("name", arguments.name),
        ("framework", starter(&recipe)?.framework.as_str()),
        ("vite", starter(&recipe)?.vite.as_str()),
    ];
    for edit in &recipe.edits {
        apply(app, edit, &given)?;
        lines.push(format!("edited {}: {}", edit.path, edit.note));
    }
    let own: Vec<_> = recipe
        .outputs
        .iter()
        .map(|output| outputs::planned(&recipe, output))
        .collect::<Result<_, _>>()?;
    lines.extend(engine::apply(app, &own, Mode::Write)?);
    // rustfmt reads the configuration of the folder it runs in.
    env::set_current_dir(app).map_err(Error::io(format!("enter {}", app.display())))?;
    lines.extend(shell::make(Path::new("."), arguments.look, Mode::Write)?);
    lines.extend(engine::apply(
        Path::new("."),
        &workflow::plan()?,
        Mode::Write,
    )?);
    Ok(lines)
}

/// Where the recipe's starter is, and what it stands on.
///
/// # Errors
///
/// [`Error::Recipe`] when the recipe names none.
pub(crate) fn starter(recipe: &Recipe) -> Result<&Starter, Error> {
    recipe
        .starter
        .as_ref()
        .ok_or_else(|| Error::Recipe("recipes/app/recipe.toml names no `[starter]`".to_owned()))
}

/// Fetches the starter at its hash into `app`, without its history. git
/// holds what it fetched to the hash.
fn fetch(starter: &Starter, app: &Path) -> Result<(), Error> {
    fs::create_dir_all(app).map_err(Error::io(format!("create {}", app.display())))?;
    ran(app, "git", &["init", "--quiet"])?;
    ran(
        app,
        "git",
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            &starter.url,
            &starter.hash,
        ],
    )?;
    ran(
        app,
        "git",
        &["checkout", "--quiet", "--detach", "FETCH_HEAD"],
    )?;
    let history = app.join(".git");
    fs::remove_dir_all(&history).map_err(Error::io(format!("remove {}", history.display())))
}

/// Refuses a checkout the new app would be in: its copy would hold itself.
fn apart(checkout: &Path, app: &Path) -> Result<(), Error> {
    let whole =
        |path: &Path| fs::canonicalize(path).map_err(Error::io(format!("find {}", path.display())));
    let home = whole(app.parent().unwrap_or(app))?;
    if home.starts_with(whole(checkout)?) {
        return Err(Error::Refused(format!(
            "the starter `{}` holds the folder the app would be made in; make the app elsewhere",
            checkout.display()
        )));
    }
    Ok(())
}

/// Copies the checkout at `from` to `to`, less what [`SKIPPED`] names.
fn copy(from: &Path, to: &Path) -> Result<(), Error> {
    let entries = fs::read_dir(from).map_err(Error::io(format!("list {}", from.display())))?;
    fs::create_dir_all(to).map_err(Error::io(format!("create {}", to.display())))?;
    for entry in entries {
        let entry = entry.map_err(Error::io(format!("list {}", from.display())))?;
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if SKIPPED.iter().any(|name| entry.file_name() == *name) {
            continue;
        }
        if path.is_dir() {
            copy(&path, &target)?;
        } else {
            fs::copy(&path, &target).map_err(Error::io(format!("copy {}", path.display())))?;
        }
    }
    Ok(())
}

/// Makes `edit` in the app at `app`, with each name of `given` put in.
fn apply(app: &Path, edit: &Edit, given: &[(&str, &str)]) -> Result<(), Error> {
    let path = app.join(&edit.path);
    let text = engine::read(&path)?.unwrap_or_default();
    let found = text.matches(&edit.from).count();
    if found != 1 {
        return Err(Error::Refused(format!(
            "the starter's `{}` holds `{}` {found} times, not once, so it is not the starter \
             `ignibyte new` knows",
            edit.path,
            edit.from.trim()
        )));
    }
    let mut to = edit.to.trim_start_matches('\n').to_owned();
    for (name, value) in given {
        to = to.replace(&format!("{{{{ {name} }}}}"), value);
    }
    fs::write(&path, text.replacen(&edit.from, &to, 1))
        .map_err(Error::io(format!("write {}", edit.path)))
}

/// Installs the packages, builds the app, makes its key, writes its
/// surface and starts its repository, in the current folder.
fn install(name: &str) -> Result<Vec<String>, Error> {
    let here = Path::new(".");
    let mut lines = Vec::new();
    let mut step = |program: &str, arguments: &[&str]| {
        ran(here, program, arguments)
            .map(|()| lines.push(format!("ran {program} {}", arguments.join(" "))))
            .map_err(|error| {
                Error::Refused(format!(
                    "{error}\nthe app's files are written in `{name}`; fix the cause there, and \
                     run that command and the ones after it: npm install, cargo build, cp \
                     .env.example .env, chmod 600 .env, cargo run -- key:generate, git init, \
                     ignibyte surface"
                ))
            })
    };
    step("npm", &["install", "--no-audit", "--no-fund"])?;
    step("cargo", &["build"])?;
    fs::copy(".env.example", ".env").map_err(Error::io("copy .env.example to .env"))?;
    private(Path::new(".env"))?;
    step("cargo", &["run", "--quiet", "--", "key:generate"])?;
    step("git", &["init", "--quiet", "--initial-branch", "main"])?;
    lines.extend(surface::make(here, None, Mode::Write)?);
    lines.push(format!(
        "next, in `{name}`: {FIRST}; `ignibyte wf start` begins a change from a commit"
    ));
    Ok(lines)
}

/// Leaves the file at `path`, which will hold the app's key, to its owner.
#[cfg(unix)]
fn private(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(Error::io(format!("keep {} private", path.display())))
}

/// A platform with no file modes keeps the folder's own rule.
#[cfg(not(unix))]
fn private(_path: &Path) -> Result<(), Error> {
    Ok(())
}

/// Runs `program` in the folder `at`, its output to this process's.
fn ran(at: &Path, program: &str, arguments: &[&str]) -> Result<(), Error> {
    let command = format!("{program} {}", arguments.join(" "));
    let status = Command::new(program)
        .args(arguments)
        .current_dir(at)
        .status()
        .map_err(|error| Error::Refused(format!("`{command}` cannot be run: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Refused(format!("`{command}` failed ({status})")))
    }
}

/// Whether `name` can be an app's package, its folder and its binary.
fn is_package(name: &str) -> bool {
    let words = name.split('-').all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    });
    words
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && !rules::is_keyword(name)
        && !TAKEN.contains(&name)
}
