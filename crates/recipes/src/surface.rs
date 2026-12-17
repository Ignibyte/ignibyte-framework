//! The surface: what an app answers, as one committed document. `ignibyte
//! surface` asks the app's own binary for its routes and its commands,
//! adds what the recipes made, and writes `surface.jsonl` and, from it, the
//! wiki; `--check` holds both files to the app.
//!
//! The document is JSON Lines: the schema's line, then one line for each
//! route, command, module, entity, part, capability and rule. A change to the
//! app is then one line of the diff, and an app's formatter, which has its own
//! layout for a `.json` file, leaves the file alone.
// TICKET-065 brings back the pages, the components, the layouts and the blocks.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::{self, Mode};
use crate::entity;
use crate::error::Error;
use crate::module;
use crate::part;
use crate::product;
use crate::role;
use crate::shell;
use crate::wiki;

/// The document's file in the app.
const FILE: &str = "surface.jsonl";

/// The document's schema.
const SCHEMA: &str = "ignibyte.surface/1";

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
}

/// The width the app's `list` is asked for. At a terminal's own, clap wraps
/// a description onto a line that reads as another command.
const WIDEST: &str = "10000";

/// The file of a crate's own root, without its suffix.
const ROOT: &str = "lib";

/// One route, as the app's `route:list --json` gives it.
#[derive(Debug, Deserialize, Serialize)]
struct Route {
    /// The methods it answers.
    methods: Vec<String>,
    /// The path, with its parameters.
    uri: String,
    /// The handler's path, or `Closure`.
    handler: String,
    /// The handler's file in the app; none for Laravel's own and a closure.
    #[serde(default, rename = "path", skip_serializing_if = "Option::is_none")]
    file: Option<String>,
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
    /// Its file, when a recipe made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

/// A thing a recipe made and recorded: an entity, a service, a job, a
/// notification, a middleware, a component, a layout, a capability or a rule.
#[derive(Debug, Default, Serialize)]
pub(crate) struct Item {
    /// Its name.
    pub(crate) name: String,
    /// What it is for; none for an entity that does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) about: Option<String>,
    /// An entity's table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) table: Option<String>,
    /// The module an entity is in; none for the app's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) module: Option<String>,
    /// An entity's fields, each `<name>: <type>`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) fields: Vec<String>,
    /// A layout's regions, or the one a block stands in.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) regions: Vec<String>,
    /// The patterns of the pages a block stands on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) pages: Vec<String>,
    /// What of the app a capability uses.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) uses: Vec<String>,
    /// Its file: an entity's is its spec.
    pub(crate) path: String,
}

/// An [`Item`]'s line, with its kind.
#[derive(Debug, Serialize)]
struct Made<'item> {
    /// `entity`, `service`, `layout`, ….
    kind: &'static str,
    /// The thing.
    #[serde(flatten)]
    item: &'item Item,
}

/// `ignibyte surface`: writes the app's surface, or in [`Mode::Check`]
/// holds `surface.jsonl` to it. `binary` is the app's built binary; when left
/// out it is `target/debug/<the package's name>`.
///
/// # Errors
///
/// [`Error::Refused`] when the binary is not built, when one of its
/// commands fails or prints what is not read, and in [`Mode::Check`] when
/// the file is behind; [`Error::Io`] when a file cannot be read or written;
/// and [`Error::Specs`] when a spec the surface reads is refused.
pub(crate) fn make(root: &Path, binary: Option<&str>, mode: Mode) -> Result<Vec<String>, Error> {
    let binary = match binary {
        Some(path) => path.to_owned(),
        None => built(root)?,
    };
    let routes = asked(root, &binary, &["route:list", "--json"])?;
    let mut routes: Vec<Route> = serde_json::from_str(&routes).map_err(|error| {
        Error::Refused(format!(
            "`{binary} route:list --json` is not read as routes: {error}"
        ))
    })?;
    let modules = module::names(root)?;
    for route in &mut routes {
        route.file = handled(root, &route.handler, &modules);
    }
    let mut listed = commands(&asked(root, &binary, &["list"])?);
    let mut things = entities(root)?;
    for (kind, item) in part::items(root)? {
        if kind != "command" {
            things.push((kind, item));
        } else if let Some(command) = listed.iter_mut().find(|one| one.name == item.name) {
            command.path = Some(item.path);
        }
    }
    things.extend(role::items(root)?);
    things.extend(product::items(root)?);
    let shell = shell::command(root)?;
    if let Some((name, path)) = shell
        && let Some(command) = listed.iter_mut().find(|one| one.name == name)
    {
        command.path = Some(path);
    }
    let mut lines = vec![Line::Surface { schema: SCHEMA }];
    lines.extend(routes.into_iter().map(Line::Route));
    lines.extend(listed.into_iter().map(Line::Command));
    lines.extend(modules.into_iter().map(|name| Line::Module { name }));
    let mut values = Vec::new();
    for line in &lines {
        values.push(json(line)?);
    }
    for (kind, item) in &things {
        values.push(json(&Made { kind, item })?);
    }
    let text: String = values.iter().map(|line| format!("{line}\n")).collect();
    let page = wiki::page(&parsed(&text));
    let mut out = Vec::new();
    for (file, text) in [(FILE, &text), (wiki::FILE, &page)] {
        out.push(hold(root, file, text, mode)?);
    }
    Ok(out)
}

/// `line` as the surface's JSON.
fn json(line: &impl Serialize) -> Result<String, Error> {
    serde_json::to_string(line)
        .map_err(|error| Error::Recipe(format!("the surface is not written as JSON: {error}")))
}

/// Writes `text` to `file`, or in [`Mode::Check`] refuses when it differs.
fn hold(root: &Path, file: &str, text: &str, mode: Mode) -> Result<String, Error> {
    let path = root.join(file);
    let committed = engine::read(&path)?;
    if committed.as_deref() == Some(text) {
        return Ok(format!("ignibyte surface: `{file}` is current"));
    }
    if mode == Mode::Check {
        return Err(Error::Refused(behind(file, committed.as_deref(), text)));
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(Error::io(format!("create {}", folder.display())))?;
    }
    fs::write(&path, text).map_err(Error::io(format!("write {file}")))?;
    Ok(format!("wrote {file}"))
}

/// Each line of a surface's `text` that is JSON.
fn parsed(text: &str) -> Vec<Value> {
    text.lines()
        .flat_map(serde_json::from_str::<Value>)
        .collect()
}

/// The lines of the app's committed surface.
///
/// # Errors
///
/// [`Error::Refused`] when the app has none, and [`Error::Io`] when it
/// cannot be read.
pub(crate) fn committed(root: &Path) -> Result<Vec<Value>, Error> {
    engine::read(&root.join(FILE))?
        .map(|text| parsed(&text))
        .ok_or_else(|| Error::Refused(format!("`{FILE}` is missing; `ignibyte surface` writes it")))
}

/// The app's entities and its modules', each with its table, its fields and
/// its spec.
fn entities(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(entity::specs(root)?
        .into_iter()
        .map(|(path, spec)| {
            let item = Item {
                module: module::of(&path).map(str::to_owned),
                fields: spec
                    .fields
                    .iter()
                    .map(|(name, field)| {
                        let to = field.to.iter().map(|to| format!(" to {to}"));
                        let read = field.read.iter().map(|read| format!(", seen by {read}"));
                        let rest: String = to.chain(read).collect();
                        format!("{name}: {}{rest}", field.ty.name())
                    })
                    .collect(),
                name: spec.name,
                about: spec.about,
                table: Some(spec.table),
                path,
                ..Item::default()
            };
            ("entity", item)
        })
        .collect())
}

/// The file of the route's `handler`: `app::http::handlers::notes::index`
/// is in `src/http/handlers/notes.rs`, or in that module's `mod.rs`, and
/// `billing::http::handlers::invoices::index` is in `modules/billing/`.
/// A handler in a module written inside a file is in that file. None for
/// Laravel's own handlers and for a closure.
fn handled(root: &Path, handler: &str, modules: &[String]) -> Option<String> {
    let (module, function) = handler.rsplit_once("::")?;
    // rustc's name for a closure: `{{closure}}`.
    if function.starts_with('{') {
        return None;
    }
    let (of, inner) = module.split_once("::").unwrap_or((module, ROOT));
    if of == "laravel" {
        return None;
    }
    let within = modules.iter().find(|name| *name == of).map(String::as_str);
    let mut inner = inner.to_owned();
    loop {
        let stem = module::place(within, &format!("src/{}", inner.replace("::", "/")));
        let found = [format!("{stem}.rs"), format!("{stem}/mod.rs")]
            .into_iter()
            .find(|path| root.join(path).is_file());
        if found.is_some() || inner == ROOT {
            return found;
        }
        inner = inner
            .rsplit_once("::")
            .map_or_else(|| ROOT.to_owned(), |(outer, _)| outer.to_owned());
    }
}

/// The app's binary where cargo builds it, `<target>/debug/<name>`: the
/// folder `CARGO_TARGET_DIR` names, or the app's own `target/`.
pub(crate) fn built(root: &Path) -> Result<String, Error> {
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
        .env("COLUMNS", WIDEST)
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
    Ok(parsed(&text)
        .iter()
        .filter(|line| wiki::text(line, "kind") == Some("command"))
        .filter_map(|line| wiki::text(line, "name").map(str::to_owned))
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
                path: None,
            })
        })
        .collect();
    out.sort_by(|left, right| left.name.cmp(&right.name));
    out
}

/// Why the check of `file` fails: the first line of `committed` that is not
/// the app's.
fn behind(file: &str, committed: Option<&str>, text: &str) -> String {
    let Some(committed) = committed else {
        return format!("`{file}` is missing; `ignibyte surface` writes it");
    };
    let mut theirs = committed.lines();
    for (nth, ours) in text.lines().enumerate() {
        let found = theirs.next();
        if found != Some(ours) {
            return format!(
                "`{file}` is behind the app at line {}: it reads `{}`, and the app gives `{}`; \
                 `ignibyte surface` rewrites it",
                nth + 1,
                found.unwrap_or_default().trim(),
                ours.trim()
            );
        }
    }
    format!(
        "`{file}` is behind the app: it has lines after line {} that the app does not give; \
         `ignibyte surface` rewrites it",
        text.lines().count()
    )
}
