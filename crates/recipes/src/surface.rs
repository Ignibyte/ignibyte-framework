//! The surface: what an app answers, as one committed document. `ignibyte
//! surface` asks the app's own binary for its routes and its commands,
//! lists its modules and its pages, and writes `surface.jsonl`; `--check` holds the file
//! to the app.
//!
//! The document is JSON Lines: the schema's line, then one line for each
//! route, command, module and page. A change to the app is then one line of the
//! diff, and an app's formatter, which has its own layout for a `.json`
//! file, leaves the file alone.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::engine;
use crate::error::Error;
use crate::module;
use crate::written;

/// The document's file in the app.
const FILE: &str = "surface.jsonl";

/// The document's schema.
const SCHEMA: &str = "ignibyte.surface/1";

/// The folder the pages are in.
const PAGES: &str = "resources/js/pages";

/// The line of `list`'s output that the commands follow.
const COMMANDS: &str = "Commands:";

/// One line of the document.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Line {
    /// The first line: the document's schema.
    Surface {
        /// [`SCHEMA`].
        schema: &'static str,
    },
    /// A route; the routes are in the router's order.
    Route(Route),
    /// A console command; the commands are by name.
    Command(Console),
    /// A module; the modules are by name.
    Module {
        /// The module's crate, which is its folder in `modules/`.
        name: String,
    },
    /// A page; the pages are by path.
    Page(Page),
}

/// One route, as the app's `route:list --json` gives it.
#[derive(Debug, Deserialize, Serialize)]
struct Route {
    /// The methods it answers.
    methods: Vec<String>,
    /// The path, with its parameters.
    uri: String,
    /// The handler's path, or `Closure`.
    handler: String,
    /// The middleware it runs through, outermost first.
    middleware: Vec<String>,
}

/// One console command.
#[derive(Debug, Serialize)]
struct Console {
    /// The command's name.
    name: String,
    /// What `list` says it does.
    about: String,
}

/// One page.
#[derive(Debug, Serialize)]
struct Page {
    /// The component's name, as a handler renders it: `notes/Index`.
    component: String,
    /// The file in the app.
    path: String,
    /// The recipe that wrote it; none for a file no recipe wrote.
    recipe: Option<String>,
}

/// `ignibyte surface`: writes the app's surface, or with `check` holds
/// `surface.jsonl` to it. `binary` is the app's built binary; when left
/// out it is `target/debug/<the package's name>`.
///
/// # Errors
///
/// [`Error::Refused`] when the binary is not built, when one of its
/// commands fails or prints what is not read, and with `check` when the
/// file is behind; [`Error::Io`] when a file cannot be read or written;
/// and what [`written::written`] returns.
pub(crate) fn make(root: &Path, binary: Option<&str>, check: bool) -> Result<Vec<String>, Error> {
    let binary = match binary {
        Some(path) => path.to_owned(),
        None => built(root)?,
    };
    let routes = asked(root, &binary, &["route:list", "--json"])?;
    let routes: Vec<Route> = serde_json::from_str(&routes).map_err(|error| {
        Error::Refused(format!(
            "`{binary} route:list --json` is not read as routes: {error}"
        ))
    })?;
    let mut lines = vec![Line::Surface { schema: SCHEMA }];
    lines.extend(routes.into_iter().map(Line::Route));
    let listed = commands(&asked(root, &binary, &["list"])?);
    lines.extend(listed.into_iter().map(Line::Command));
    let modules = module::names(root)?;
    lines.extend(modules.into_iter().map(|name| Line::Module { name }));
    lines.extend(pages(root)?.into_iter().map(Line::Page));
    let mut text = String::new();
    for line in &lines {
        let json = serde_json::to_string(line).map_err(|error| {
            Error::Recipe(format!("the surface is not written as JSON: {error}"))
        })?;
        text.push_str(&json);
        text.push('\n');
    }
    let committed = engine::read(&root.join(FILE))?;
    if committed.as_deref() == Some(text.as_str()) {
        return Ok(vec![format!("ignibyte surface: `{FILE}` is current")]);
    }
    if check {
        return Err(Error::Refused(behind(committed.as_deref(), &text)));
    }
    fs::write(root.join(FILE), &text).map_err(Error::io(format!("write {FILE}")))?;
    Ok(vec![format!("wrote {FILE}")])
}

/// The app's binary where cargo builds it, `<target>/debug/<name>`: the
/// folder `CARGO_TARGET_DIR` names, or the app's own `target/`.
fn built(root: &Path) -> Result<String, Error> {
    let manifest = engine::read(&root.join("Cargo.toml"))?.unwrap_or_default();
    let name = toml::from_str::<toml::Value>(&manifest)
        .ok()
        .and_then(|value| {
            value
                .get("package")?
                .get("name")?
                .as_str()
                .map(str::to_owned)
        });
    let Some(name) = name else {
        return Err(Error::Refused(
            "`Cargo.toml` names no package, so the app's binary is not found; name it with `--bin`"
                .to_owned(),
        ));
    };
    let target = std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".to_owned());
    let path = format!("{target}/debug/{name}");
    if root.join(&path).is_file() {
        Ok(path)
    } else {
        Err(Error::Refused(format!(
            "`{path}` is not built, and the surface is what the app's binary says; run `cargo \
             build` in the app, or name the binary with `--bin`"
        )))
    }
}

/// What the app's binary prints for `arguments`.
fn asked(root: &Path, binary: &str, arguments: &[&str]) -> Result<String, Error> {
    let command = format!("{binary} {}", arguments.join(" "));
    let output = Command::new(binary)
        .args(arguments)
        .current_dir(root)
        .output()
        .map_err(|error| Error::Refused(format!("`{command}` cannot be run: {error}")))?;
    if !output.status.success() {
        return Err(Error::Refused(format!(
            "`{command}` failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    String::from_utf8(output.stdout)
        .map_err(|error| Error::Refused(format!("`{command}` printed what is not text: {error}")))
}

/// The console commands the app's committed surface names; none when the
/// app has no surface yet.
///
/// # Errors
///
/// [`Error::Io`] when the file cannot be read.
pub(crate) fn known(root: &Path) -> Result<Vec<String>, Error> {
    let text = engine::read(&root.join(FILE))?.unwrap_or_default();
    let lines = text.lines().map(serde_json::from_str::<serde_json::Value>);
    Ok(lines
        .flatten()
        .filter(|line| line.get("kind").and_then(|kind| kind.as_str()) == Some("command"))
        .filter_map(|line| line.get("name")?.as_str().map(str::to_owned))
        .collect())
}

/// The commands in `list`'s output: after the `Commands:` line, each line
/// of two spaces, a name, spaces and a description. A group's heading has
/// one space and no description.
fn commands(listing: &str) -> Vec<Console> {
    let mut out: Vec<Console> = listing
        .lines()
        .skip_while(|line| line.trim() != COMMANDS)
        .filter_map(|line| {
            let rest = line.strip_prefix("  ")?;
            let (name, about) = rest.split_once(' ')?;
            (!name.is_empty()).then(|| Console {
                name: name.to_owned(),
                about: about.trim().to_owned(),
            })
        })
        .collect();
    out.sort_by(|left, right| left.name.cmp(&right.name));
    out
}

/// Every `.tsx` under the pages' folder, each with the recipe that wrote
/// it.
fn pages(root: &Path) -> Result<Vec<Page>, Error> {
    let written = written::written(root)?;
    let mut out = Vec::new();
    let mut pending = vec![PAGES.to_owned()];
    while let Some(folder) = pending.pop() {
        let entries = match fs::read_dir(root.join(&folder)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(Error::io(format!("list {folder}"))(error)),
        };
        for entry in entries {
            let entry = entry.map_err(Error::io(format!("list {folder}")))?;
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                pending.push(path);
            } else if let Some(component) = path
                .strip_prefix(PAGES)
                .and_then(|rest| rest.strip_prefix('/'))
                .and_then(|rest| rest.strip_suffix(".tsx"))
            {
                let recipe = written
                    .iter()
                    .find(|file| file.path == Path::new(&path))
                    .map(|file| file.recipe.clone());
                out.push(Page {
                    component: component.to_owned(),
                    path,
                    recipe,
                });
            }
        }
    }
    out.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(out)
}

/// Why the check fails: the first line of `committed` that is not the
/// app's.
fn behind(committed: Option<&str>, text: &str) -> String {
    let Some(committed) = committed else {
        return format!("`{FILE}` is missing; `ignibyte surface` writes it");
    };
    let mut theirs = committed.lines();
    for (nth, ours) in text.lines().enumerate() {
        let found = theirs.next();
        if found != Some(ours) {
            return format!(
                "`{FILE}` is behind the app at line {}: it reads `{}`, and the app gives `{}`; \
                 `ignibyte surface` rewrites it",
                nth + 1,
                found.unwrap_or_default().trim(),
                ours.trim()
            );
        }
    }
    format!(
        "`{FILE}` is behind the app: it has lines after line {} that the app does not give; \
         `ignibyte surface` rewrites it",
        text.lines().count()
    )
}
