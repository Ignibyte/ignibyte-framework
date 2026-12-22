//! The `module` recipe: `ignibyte make:module` writes a crate in the app's
//! `modules/`, and `ignibyte regenerate` keeps its generated files and the
//! app's list of modules current.
//!
//! A module holds what the app's root holds, in the same folders, but for
//! the frontend, which stays in the app's `resources/`. So a recipe plans
//! an output the same way for both and asks [`place`] where it goes.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Serialize;

use crate::catalog;
use crate::catalog::Recipe;
use crate::engine;
use crate::engine::Anchor;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::error::Error;
use crate::outputs;
use crate::render;
use crate::rules;
use crate::shell;

/// The folder of the app's modules.
const FOLDER: &str = "modules";

/// The output whose file says a folder is a module.
const MARK: &str = "provider";

/// The app's manifest.
pub(crate) const MANIFEST: &str = "Cargo.toml";

/// Names no module has: the app's library, the crates Rust gives every
/// crate, and the framework's library.
const RESERVED: [&str; 7] = [
    "alloc",
    "app",
    "core",
    "laravel",
    "proc_macro",
    "std",
    "test",
];

/// What a module's templates are given.
#[derive(Debug, Serialize)]
struct Module {
    /// The name: `Billing`.
    name: String,
    /// The folder's and the crate's name: `billing`.
    file: String,
    /// The version of the framework the app asks for.
    framework: String,
    /// Whether the module has an entity.
    models: bool,
    /// Whether an entity of it has a crud.
    crud: bool,
}

/// What the app's list of modules is given.
#[derive(Debug, Serialize)]
struct Listing<'modules> {
    /// Every module.
    modules: &'modules [Module],
}

/// The module a file of the app at `path` is in; none for the app's own.
pub(crate) fn of(path: &str) -> Option<&str> {
    path.strip_prefix(FOLDER)?
        .strip_prefix('/')?
        .split('/')
        .next()
}

/// Where an output of `module`, or of the app when none, goes: `path` in
/// the module's folder, unless it is under `resources/`.
pub(crate) fn place(module: Option<&str>, path: &str) -> String {
    match module {
        Some(module) if !path.starts_with("resources/") => format!("{FOLDER}/{module}/{path}"),
        Some(_) | None => path.to_owned(),
    }
}

/// Every module of the app at `root`, by its crate's name, in order: each
/// folder in `modules/` with a provider.
///
/// # Errors
///
/// [`Error::Io`] when the folder cannot be listed.
pub(crate) fn names(root: &Path) -> Result<Vec<String>, Error> {
    let provider = catalog::recipe("module")?.output(MARK)?.path.clone();
    let entries = match fs::read_dir(root.join(FOLDER)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(format!("list {FOLDER}"))(error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Error::io(format!("list {FOLDER}")))?;
        if entry.path().join(&provider).is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// The module `name`, as `--module` gives it.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no such module.
pub(crate) fn named<'name>(root: &Path, name: &'name str) -> Result<&'name str, Error> {
    if names(root)?.iter().any(|module| module == name) {
        return Ok(name);
    }
    Err(Error::Refused(format!(
        "the app has no module `{name}`; `ignibyte make:module {}` makes one",
        rules::pascal(name)
    )))
}

/// `ignibyte make:module`: the module `name`. `entities` are the paths of
/// the app's specs, and `cruds` of those with a crud.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell, or `name` is no module's
/// or is taken; and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    name: &str,
    entities: &[&str],
    cruds: &[&str],
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let file = rules::snake(name);
    if !rules::is_pascal(name) || rules::is_keyword(&file) || RESERVED.contains(&file.as_str()) {
        return Err(Error::Refused(format!(
            "`{name}` is not a module's name: Pascal case, as `Billing`, whose snake case is \
             no Rust keyword and none of {}",
            RESERVED.join(", ")
        )));
    }
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, whose user a module's provider is given; run `ignibyte \
             make:shell` first"
                .to_owned(),
        ));
    }
    if root.join(FOLDER).join(&file).exists() {
        return Err(Error::Refused(format!("`{FOLDER}/{file}` exists")));
    }
    if depended(root)?.contains(&file) {
        return Err(Error::Refused(format!(
            "`{MANIFEST}` already names a crate `{file}`; choose another name"
        )));
    }
    let mut names = names(root)?;
    names.push(file);
    names.sort();
    engine::apply(root, &plan(root, &names, entities, cruds)?, mode)
}

/// What `regenerate` writes for the modules, given the paths of the app's
/// specs and of those with a crud; nothing when the app has no module.
///
/// # Errors
///
/// What [`names`] and the recipe's rendering return.
pub(crate) fn current(
    root: &Path,
    entities: &[&str],
    cruds: &[&str],
) -> Result<Vec<Planned>, Error> {
    let names = names(root)?;
    if names.is_empty() {
        return Ok(Vec::new());
    }
    plan(root, &names, entities, cruds)
}

/// Everything the recipe writes for the modules `names`.
fn plan(
    root: &Path,
    names: &[String],
    entities: &[&str],
    cruds: &[&str],
) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("module")?;
    let framework = framework(root)?;
    let holders = |paths: &[&str]| -> BTreeSet<String> {
        let modules = paths.iter().filter_map(|path| of(path));
        modules.map(str::to_owned).collect()
    };
    let (with_models, with_crud) = (holders(entities), holders(cruds));
    let modules: Vec<Module> = names
        .iter()
        .map(|file| Module {
            name: rules::pascal(file),
            file: file.clone(),
            framework: framework.clone(),
            models: with_models.contains(file),
            crud: with_crud.contains(file),
        })
        .collect();
    let mut out = Vec::new();
    for module in &modules {
        for id in ["manifest", "library", "library-region", MARK, "build"] {
            let output = recipe.output(id)?;
            let mut planned = outputs::rendered(&recipe, output, &[], module)?;
            planned.path = place(Some(&module.file), &planned.path);
            planned.region.clone_from(&output.region);
            out.push(planned);
        }
        if module.crud {
            out.extend(pages(&recipe, module)?);
        }
        out.push(dependency(&recipe, module)?);
    }
    let listing = Listing { modules: &modules };
    out.push(outputs::rendered(
        &recipe,
        recipe.output("app-modules")?,
        &[],
        &listing,
    )?);
    for id in ["app-module-wire", "app-provider-wire"] {
        out.push(outputs::planned(&recipe, recipe.output(id)?)?);
    }
    Ok(out)
}

/// The shell's outputs a module has a copy of, as it names none of the app's.
const COPIED: [&str; 6] = [
    "page-clock",
    "page-drawn",
    "page-fields",
    "page-list",
    "page-marks",
    "page-messages",
];

/// What the pages of `module` are answered with. A module depends on nothing of
/// the app's, so it has a copy of its own of what the shell gives the app.
fn pages(recipe: &Recipe, module: &Module) -> Result<Vec<Planned>, Error> {
    let shell = catalog::recipe("shell")?;
    let mut out = vec![outputs::planned(recipe, recipe.output("page")?)?];
    for id in COPIED {
        out.push(outputs::planned(&shell, shell.output(id)?)?);
    }
    for planned in &mut out {
        planned.path = place(Some(&module.file), &planned.path);
    }
    Ok(out)
}

/// The line of the app's manifest that names `module`.
fn dependency(recipe: &Recipe, module: &Module) -> Result<Planned, Error> {
    let output = recipe.output("app-dependency-wire")?;
    let line = output.text.as_deref().unwrap_or_default();
    Ok(Planned {
        path: output.path.clone(),
        kind: output.kind,
        recipe: recipe.id.clone(),
        text: render::path(recipe, line, &[("file", &module.file)])?,
        region: None,
        anchor: output
            .after
            .clone()
            .map(|holds| Anchor { holds, after: true }),
    })
}

/// The app's manifest, parsed.
///
/// # Errors
///
/// [`Error::Refused`] when it is missing or is not TOML.
fn manifest(root: &Path) -> Result<toml::Value, Error> {
    let text = engine::read(&root.join(MANIFEST))?.unwrap_or_default();
    toml::from_str(&text)
        .map_err(|error| Error::Refused(format!("`{MANIFEST}` is not read: {}", error.message())))
}

/// The crates the app's manifest names: its package and its dependencies.
fn depended(root: &Path) -> Result<Vec<String>, Error> {
    let manifest = manifest(root)?;
    let package = manifest.get("package").and_then(|table| table.get("name"));
    let mut out: Vec<String> = package
        .and_then(toml::Value::as_str)
        .map(|name| name.replace('-', "_"))
        .into_iter()
        .collect();
    let tables = manifest.get("dependencies").and_then(toml::Value::as_table);
    out.extend(
        tables
            .into_iter()
            .flat_map(|table| table.keys())
            .map(|name| name.replace('-', "_")),
    );
    Ok(out)
}

/// The version of `laravel-rust` the app's manifest asks for.
///
/// # Errors
///
/// [`Error::Refused`] when it names none.
fn framework(root: &Path) -> Result<String, Error> {
    let manifest = manifest(root)?;
    let asked = manifest
        .get("dependencies")
        .and_then(|all| all.get("laravel-rust"));
    asked
        .and_then(|asked| asked.get("version").unwrap_or(asked).as_str())
        .map(str::to_owned)
        .ok_or_else(|| {
            Error::Refused(format!(
                "`{MANIFEST}` gives no version of `laravel-rust`, which a module must share"
            ))
        })
}
