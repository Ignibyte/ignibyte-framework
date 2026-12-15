//! The data detector's planted cases (CONSTITUTION §0). `planted/data/` is
//! an app with two modules, whose violating lines are marked `caught:
//! <rule>`. The detector must name exactly those lines with those rules,
//! and nothing in an app only recipes wrote.

use std::collections::BTreeSet;
use std::path::Path;

use ignibyte_gates::data;

use crate::support;
use crate::support::Case;

/// The planted app.
const PLANTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/planted/data");

#[test]
fn the_planted_data_cases_are_each_named() -> Result<(), String> {
    let root = Path::new(PLANTED);
    let marked = support::marks(root)?;
    let found: BTreeSet<Case> = data::check(root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|finding| (finding.path, finding.line, finding.rule.name().to_owned()))
        .collect();
    if marked.len() == 17 && marked == found {
        return Ok(());
    }
    Err(format!(
        "the data detector and the seventeen marks in {PLANTED} disagree: marked {marked:#?}; \
         named {found:#?}"
    ))
}

#[test]
fn an_app_only_recipes_wrote_crosses_no_data_boundary() -> Result<(), String> {
    let found = data::check(Path::new(support::MODULE)).map_err(|error| error.to_string())?;
    if found.is_empty() {
        return Ok(());
    }
    Err(format!("the module golden crosses a boundary: {found:#?}"))
}
