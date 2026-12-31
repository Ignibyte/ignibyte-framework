//! `ignibyte find`: what the app has of a thing, and which recipe makes
//! one. It reads the committed surface and the recipes, so it needs no
//! build and no database.

use std::path::Path;

use serde_json::Value;

use crate::catalog;
use crate::catalog::Kind;
use crate::error::Error;
use crate::surface;
use crate::wiki;

/// The keys of a surface line that name the thing; the rest of a line, a
/// route's middleware say, would match nearly every search.
const NAMED: [&str; 11] = [
    "name",
    "component",
    "about",
    "path",
    "uri",
    "handler",
    "table",
    "module",
    "fields",
    "uses",
    "writes",
];

/// The kind a recipe is found as.
const RECIPE: &str = "recipe";

/// Every kind a thing is found as.
const KINDS: [&str; 23] = [
    "entity",
    "role",
    "page",
    "route",
    "command",
    "service",
    "check",
    "job",
    "notification",
    "middleware",
    "component",
    "block",
    "action",
    "feed",
    "export",
    "calculator",
    "seed",
    "guide",
    "layout",
    "module",
    "capability",
    "rule",
    RECIPE,
];

/// The lines for everything that has each word of `asked`, in any case:
/// the app's things, then the recipes, with the files each gives the app to
/// edit that have them. `kind` keeps one kind alone.
///
/// # Errors
///
/// [`Error::Refused`] when `kind` is none, when the app has no surface, and
/// when nothing is found; [`Error::Io`] when the surface cannot be read.
pub(crate) fn run(root: &Path, asked: &str, kind: Option<&str>) -> Result<Vec<String>, Error> {
    if let Some(kind) = kind.filter(|kind| !KINDS.contains(kind)) {
        return Err(Error::Refused(format!(
            "`{kind}` is not a kind: {}",
            KINDS.map(|kind| format!("`{kind}`")).join(", ")
        )));
    }
    let words: Vec<String> = asked.split_whitespace().map(str::to_lowercase).collect();
    let has = |text: &str| {
        let text = text.to_lowercase();
        words.iter().all(|word| text.contains(word))
    };
    let wanted = |found: &str| kind.is_none_or(|kind| kind == found);
    let mut out = Vec::new();
    for line in surface::committed(root)? {
        let found = wiki::text(&line, "kind").unwrap_or_default();
        let said: Vec<String> = NAMED
            .iter()
            .filter_map(|key| line.get(key))
            .map(Value::to_string)
            .collect();
        if wanted(found) && has(&said.join(" ")) {
            out.extend(thing(found, &line));
        }
    }
    for recipe in catalog::recipes()? {
        let said = format!("{} {} {}", recipe.command, recipe.capability, recipe.about);
        let seams: Vec<String> = recipe
            .outputs
            .iter()
            .filter(|output| output.kind == Kind::Seam)
            .map(|output| format!("  {}: {}", output.path, output.note))
            .filter(|line| has(line))
            .collect();
        if wanted(RECIPE) && (has(&said) || !seams.is_empty()) {
            out.push(format!("{RECIPE} `{}`: {}", recipe.command, recipe.about));
            out.extend(seams);
        }
    }
    if out.is_empty() {
        return Err(Error::Refused(format!(
            "nothing in the app or the recipes has `{asked}`"
        )));
    }
    Ok(out)
}

/// What is printed of one line of the surface: the thing, and its file.
fn thing(kind: &str, line: &Value) -> Vec<String> {
    let name = wiki::name(line);
    let about = wiki::text(line, "about").or_else(|| wiki::text(line, "handler"));
    let mut out = vec![match about {
        Some(about) => format!("{kind} `{name}`: {about}"),
        None => format!("{kind} `{name}`"),
    }];
    out.extend(wiki::text(line, "path").map(|path| format!("  {path}")));
    out
}
