//! `ignibyte handwritten`: what a person or an agent wrote into the app's
//! seams, each held to what its recipe would write there now.
//!
//! The recipes plan every file from the specs, seams included, as `regenerate`
//! does. A seam that is there is either as its recipe would write it, or has
//! lines its recipe would not; those lines are the hand's. The scenarios'
//! specs (`tests/product/`), whose steps the model says in words alone, and the
//! specs of the app (a `.toml` seam), which say what it has, are counted apart
//! from the code. A file in a recipe's folder that no recipe wrote is the scaffold
//! detector's, which `ignibyte check` runs.

use std::collections::BTreeMap;
use std::path::Path;

use crate::catalog::Kind;
use crate::engine;
use crate::entity;
use crate::error::Error;

/// The folder of the scenarios' specs and what they share.
const SCENARIOS: &str = "tests/product/";

/// A seam that is there.
struct Seam {
    /// Its path in the app.
    path: String,
    /// The recipe that wrote it.
    recipe: String,
    /// The lines it has that its recipe would not write, blank lines aside.
    added: usize,
}

/// `ignibyte handwritten`: a Markdown report of the app at `root`'s seams, the
/// code's, the scenarios' and then the specs', each filled one with the lines written into it,
/// and the totals. `ignibyte handwritten > HANDWRITTEN.md` keeps it.
///
/// # Errors
///
/// What the recipes' plan returns ([`Error::Specs`] for a spec that is
/// refused), and [`Error::Io`] for a seam that cannot be read.
pub(crate) fn run(root: &Path) -> Result<Vec<String>, Error> {
    let mut by_path = BTreeMap::new();
    for planned in entity::planned(root)? {
        if planned.kind == Kind::Seam {
            by_path.entry(planned.path.clone()).or_insert(planned);
        }
    }
    let mut code = Vec::new();
    let mut scenarios = Vec::new();
    let mut specs = Vec::new();
    for (path, planned) in by_path {
        let Some(now) = engine::read(&root.join(&path))? else {
            continue;
        };
        let seam = Seam {
            added: added(&planned.text, &now),
            path,
            recipe: planned.recipe,
        };
        if seam.path.starts_with(SCENARIOS) {
            scenarios.push(seam);
        } else if Path::new(&seam.path)
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            specs.push(seam);
        } else {
            code.push(seam);
        }
    }
    let mut out = vec![
        "# Written by hand".to_owned(),
        String::new(),
        "What was written into the app's seams beyond what their recipes write, from `ignibyte handwritten`."
            .to_owned(),
    ];
    out.extend(section("The code", "Seam", &code));
    out.extend(section("The scenarios", "Scenario", &scenarios));
    out.extend(section("The specs", "Spec", &specs));
    Ok(out)
}

/// The lines of one kind of seam: a sentence of the totals, then a table of
/// each filled one, by its path.
fn section(heading: &str, column: &str, seams: &[Seam]) -> Vec<String> {
    let filled: Vec<&Seam> = seams.iter().filter(|seam| seam.added > 0).collect();
    let lines: usize = filled.iter().map(|seam| seam.added).sum();
    let as_written = seams.len().saturating_sub(filled.len());
    let mut out = vec![
        String::new(),
        format!("## {heading}"),
        String::new(),
        format!(
            "{} are as their recipes write them; {} have {lines} lines written by hand.",
            counted(as_written),
            counted(filled.len()),
        ),
    ];
    if filled.is_empty() {
        return out;
    }
    out.push(String::new());
    out.push(format!("| {column} | Recipe | Lines by hand |"));
    out.push("| --- | --- | ---: |".to_owned());
    for seam in filled {
        out.push(format!(
            "| `{}` | `{}` | {} |",
            seam.path, seam.recipe, seam.added
        ));
    }
    out
}

/// `1 seam` or `n seams`.
fn counted(seams: usize) -> String {
    if seams == 1 {
        "1 seam".to_owned()
    } else {
        format!("{seams} seams")
    }
}

/// How many lines of `now` are not lines of `planned`, each line of `planned`
/// matching once, wherever it stands. Blank lines are not counted.
pub(crate) fn added(planned: &str, now: &str) -> usize {
    let mut left: BTreeMap<&str, usize> = BTreeMap::new();
    for line in planned.lines().filter(|line| !line.trim().is_empty()) {
        *left.entry(line).or_default() += 1;
    }
    let mut count = 0_usize;
    for line in now.lines().filter(|line| !line.trim().is_empty()) {
        match left.get_mut(line) {
            Some(times) if *times > 0 => *times -= 1,
            _ => count = count.saturating_add(1),
        }
    }
    count
}
