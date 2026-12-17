//! The markup detector's planted cases (CONSTITUTION §0). `planted/markup/`
//! is an app whose violating lines are marked `caught: <rule>`, after `//`
//! in Rust and TSX, and inside a comment in a template. The detector must name
//! exactly those lines with those rules, and nothing in the files beside
//! them.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_gates::files;
use ignibyte_gates::markup;

/// The planted app.
const PLANTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/planted/markup");

/// What a mark starts with.
const MARK: &str = "caught: ";

/// A file, a line and a rule's name.
type Case = (PathBuf, usize, String);

/// Every marked line under `root`. A mark's rule is the first word after
/// it, so a note may follow.
fn marks(root: &Path) -> Result<BTreeSet<Case>, String> {
    let mut cases = BTreeSet::new();
    let paths = files::files(root).map_err(|error| error.to_string())?;
    for path in paths {
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        for (index, line) in text.lines().enumerate() {
            let rule = line
                .split_once(MARK)
                .and_then(|(_, rules)| rules.split_whitespace().next());
            if let Some(rule) = rule {
                cases.insert((path.clone(), index + 1, rule.to_owned()));
            }
        }
    }
    Ok(cases)
}

#[test]
fn the_planted_markup_cases_are_each_named() -> Result<(), String> {
    let root = Path::new(PLANTED);
    let marked = marks(root)?;
    let found: BTreeSet<Case> = markup::check(root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|finding| {
            (
                finding.path,
                finding.line,
                finding.rule.parts().0.to_owned(),
            )
        })
        .collect();
    if marked.len() < 30 {
        return Err(format!(
            "{PLANTED} holds {} marked lines; the thirty planted cases (ten `tag`, one `tsx`, \
             one `template`, and eighteen of what a template may not print) are gone",
            marked.len()
        ));
    }
    let missed: Vec<&Case> = marked.difference(&found).collect();
    let extra: Vec<&Case> = found.difference(&marked).collect();
    if missed.is_empty() && extra.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the markup detector and the marks in {PLANTED} disagree: marked and not named \
         {missed:?}; named and not marked {extra:?}"
    ))
}
