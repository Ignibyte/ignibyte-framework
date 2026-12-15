//! The detector's entry: one walk of the app's `src/` and its modules',
//! each mark held to the recipe that wrote its file or to Laravel's
//! starter.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_recipes::Kind;
use ignibyte_recipes::Maker;

use super::finding::Finding;
use super::finding::Rule;
use super::marks::Found;
use super::marks::Mark;
use super::starter;
use crate::error::Error;
use crate::files;

/// The folder of the app's Rust.
const SOURCE: &str = "src";

/// The folder of the app's modules.
const MODULES: &str = "modules";

/// The app's surface, which names each route's handler.
const SURFACE: &str = "surface.jsonl";

/// Judges every `.rs` file under `src/` and `modules/*/src/` of the app at
/// `root` and answers the findings in path and line order. An empty answer
/// is a pass. An app with no `src/` has nothing to judge.
///
/// # Errors
///
/// [`Error::Written`] when the written set or the recipes cannot be read,
/// [`Error::Read`] when a folder or file cannot be read, and
/// [`Error::Parse`] when a `.rs` file does not lex.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    let recipes = |cause| Error::Written {
        root: root.to_path_buf(),
        source: cause,
    };
    let makers = ignibyte_recipes::makers().map_err(recipes)?;
    let written = ignibyte_recipes::written(root).map_err(recipes)?;
    // A region or a wire is the recipe's lines in a file of the app's own,
    // so it gives the rest of that file no leave.
    let writers: BTreeMap<&Path, &str> = written
        .iter()
        .filter(|file| !matches!(file.kind, Kind::Region | Kind::Wire))
        .map(|file| (file.path.as_path(), file.recipe.as_str()))
        .collect();
    let handlers = handlers(root)?;
    let mut findings = Vec::new();
    for path in files::sources(root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        let found = Found::of(files::tokens(&path)?);
        let mut marks = found.marks;
        let named = handlers.get(relative.as_path()).map(Vec::as_slice);
        for name in named.unwrap_or_default() {
            let line = found
                .functions
                .iter()
                .find(|(function, _)| function == name)
                .map_or(1, |(_, line)| *line);
            marks.push(Mark {
                name: "handler",
                line,
            });
        }
        marks.sort_by_key(|mark| mark.line);
        let writer = writers.get(relative.as_path()).copied();
        findings.extend(judged(&relative, &marks, writer, &makers));
    }
    findings.sort();
    Ok(findings)
}

/// The findings among `marks`, the marks of the file at `path`, which the
/// recipe `writer` wrote, if any did.
fn judged(path: &Path, marks: &[Mark], writer: Option<&str>, makers: &[Maker]) -> Vec<Finding> {
    let file = path.to_string_lossy();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut findings = Vec::new();
    for mark in marks {
        let count = seen.entry(mark.name).or_insert(0);
        *count += 1;
        let allowed = writer.is_some_and(|recipe| {
            makers
                .iter()
                .any(|maker| maker.recipe == recipe && maker.marks.iter().any(|m| m == mark.name))
        });
        let held = starter::holds(&file, mark.name);
        let rule = match (allowed, held) {
            (true, _) => continue,
            (false, 0) => Rule::Elsewhere,
            (false, held) if *count <= held => continue,
            (false, _) => Rule::Extra,
        };
        findings.push(Finding {
            path: path.to_path_buf(),
            line: mark.line,
            rule,
            mark: mark.name.to_owned(),
            commands: makers
                .iter()
                .filter(|maker| maker.makes.iter().any(|m| m == mark.name))
                .map(|maker| maker.command.clone())
                .collect(),
        });
    }
    findings
}

/// The functions the app's routes name as handlers, by the file each is
/// in: `app::http::handlers::notes::index` is `index` in
/// `src/http/handlers/notes.rs`, or in that module's `mod.rs`, and
/// `billing::http::handlers::invoices::index` is in `modules/billing/`.
/// None when the app has no surface file.
fn handlers(root: &Path) -> Result<BTreeMap<PathBuf, Vec<String>>, Error> {
    let path = root.join(SURFACE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(cause) => {
            return Err(Error::Read {
                path,
                source: cause,
            });
        }
    };
    let crates = files::modules(root)?;
    let mut out: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for line in text.lines() {
        let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let handler = entry.get("handler").and_then(serde_json::Value::as_str);
        let mut segments: Vec<&str> = handler.unwrap_or_default().split("::").collect();
        let Some(function) = segments.pop() else {
            continue;
        };
        // The first segment is the app's crate or a module's; a handler of
        // Laravel's own, and a closure, have no file here.
        let Some((of, inner)) = segments.split_first() else {
            continue;
        };
        if *of == "laravel" {
            continue;
        }
        let source = if crates.iter().any(|module| module == of) {
            Path::new(MODULES).join(of).join(SOURCE)
        } else {
            PathBuf::from(SOURCE)
        };
        // A handler in the crate's root has no module between.
        let module = if inner.is_empty() {
            source.join("lib")
        } else {
            source.join(inner.join("/"))
        };
        let file = [module.with_extension("rs"), module.join("mod.rs")]
            .into_iter()
            .find(|candidate| root.join(candidate).is_file());
        if let Some(file) = file {
            let functions = out.entry(file).or_default();
            if !functions.iter().any(|name| name == function) {
                functions.push(function.to_owned());
            }
        }
    }
    Ok(out)
}
