//! The views detector's planted cases (CONSTITUTION §0). `planted/views/` is an
//! app whose violating lines are marked `caught: <rule>`. The detector must name
//! exactly those lines with those rules, and nothing in an app only recipes
//! wrote.

use std::collections::BTreeSet;
use std::path::Path;

use ignibyte_gates::views;

use crate::support;
use crate::support::Case;

/// The planted app.
const PLANTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/planted/views");

/// How many lines of it are marked.
const MARKS: usize = 31;

/// The apps with pages, which only recipes wrote: the shell's alone, a page and a
/// layout of the app's own, blocks, and pages made from drafts.
const PAGES: [&str; 4] = [
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/shell/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/page/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/block/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/vibe/golden"
    ),
];

#[test]
fn the_planted_views_cases_are_each_named() -> Result<(), String> {
    let root = Path::new(PLANTED);
    let marked = support::marks(root)?;
    let found: BTreeSet<Case> = views::check(root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|finding| (finding.path, finding.line, finding.rule.name().to_owned()))
        .collect();
    if marked.len() == MARKS && marked == found {
        return Ok(());
    }
    Err(format!(
        "the views detector and the {MARKS} marks in {PLANTED} disagree: marked {marked:#?}; \
         named {found:#?}"
    ))
}

#[test]
fn the_pages_recipes_wrote_read_what_they_are_given() -> Result<(), String> {
    let mut found = Vec::new();
    for app in PAGES {
        found.extend(views::check(Path::new(app)).map_err(|error| error.to_string())?);
    }
    if found.is_empty() {
        return Ok(());
    }
    let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
    Err(lines.join("\n"))
}
