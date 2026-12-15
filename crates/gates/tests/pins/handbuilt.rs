//! The hand-built detector's planted cases (CONSTITUTION §0).
//! `planted/handbuilt/` is an app no recipe wrote into, with a surface:
//! each violating line is marked `caught: <rule>`. The detector must name
//! exactly those lines with those rules, and nothing in an app only
//! recipes wrote.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_gates::files;
use ignibyte_gates::handbuilt;

use crate::support;

/// The planted app.
const PLANTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/planted/handbuilt");

/// The apps only recipes wrote.
const GOLDENS: [&str; 2] = [
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/crud/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/page/golden"
    ),
];

/// What a mark starts with.
const MARK: &str = "caught: ";

/// A file, a line and a rule's name.
type Case = (PathBuf, usize, String);

/// Every marked line under `root`, each file relative to it.
fn marks(root: &Path) -> Result<BTreeSet<Case>, String> {
    let mut cases = BTreeSet::new();
    for path in files::files(root).map_err(|error| error.to_string())? {
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        for (index, line) in text.lines().enumerate() {
            let rule = line
                .split_once(MARK)
                .and_then(|(_, rules)| rules.split_whitespace().next());
            if let Some(rule) = rule {
                let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
                cases.insert((relative, index + 1, rule.to_owned()));
            }
        }
    }
    Ok(cases)
}

#[test]
fn the_planted_hand_built_cases_are_each_named() -> Result<(), String> {
    let root = Path::new(PLANTED);
    let marked = marks(root)?;
    let found: BTreeSet<Case> = handbuilt::check(root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|finding| (finding.path, finding.line, finding.rule.name().to_owned()))
        .collect();
    if marked.len() < 12 {
        return Err(format!(
            "{PLANTED} holds {} marked lines; the twelve planted cases (ten `elsewhere`, two \
             `extra`) are gone",
            marked.len()
        ));
    }
    let missed: Vec<&Case> = marked.difference(&found).collect();
    let extra: Vec<&Case> = found.difference(&marked).collect();
    if missed.is_empty() && extra.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the hand-built detector and the marks in {PLANTED} disagree: marked and not named \
         {missed:?}; named and not marked {extra:?}"
    ))
}

#[test]
fn a_finding_names_the_command_that_makes_the_capability() -> Result<(), String> {
    let found = handbuilt::check(Path::new(PLANTED)).map_err(|error| error.to_string())?;
    let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
    for want in [
        "elsewhere src/models/order.rs:5: a `model` in a file no recipe wrote for one; \
         `ignibyte make:entity` makes one",
        "elsewhere src/http/handlers/hand.rs:4: a `handler` in a file no recipe wrote for one; \
         `ignibyte make:crud` or `ignibyte make:page` makes one",
        "elsewhere src/jobs.rs:5: a `job` in a file no recipe wrote for one; no recipe makes \
         one of the app's own yet",
        "extra src/http/middleware/mod.rs:8: a `middleware` more than Laravel's starter has in \
         this file; no recipe makes one of the app's own yet",
    ] {
        if !lines.iter().any(|line| line == want) {
            return Err(format!("no finding reads `{want}`; they read {lines:#?}"));
        }
    }
    Ok(())
}

#[test]
fn an_app_only_recipes_wrote_has_no_hand_built_capability() -> Result<(), String> {
    for golden in GOLDENS {
        let found = handbuilt::check(Path::new(golden)).map_err(|error| error.to_string())?;
        if !found.is_empty() {
            let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
            return Err(format!(
                "{golden} is an app only recipes wrote, and the hand-built detector names \
                 {lines:#?}"
            ));
        }
    }
    Ok(())
}

/// A recipe's region or wire in a file gives the rest of that file no
/// leave: `src/http/middleware/mod.rs` holds the shell's region, and a
/// second middleware there is still the app's own.
#[test]
fn a_region_does_not_cover_the_file_it_is_in() -> Result<(), String> {
    const FILE: &str = "src/http/middleware/mod.rs";
    let root = support::copy(Path::new(GOLDENS[0]), "handbuilt")?;
    let path = root.join(FILE);
    let text = fs::read_to_string(&path).map_err(|error| format!("{FILE}: {error}"))?;
    let line = text.lines().count() + 2;
    fs::write(
        &path,
        format!("{text}\n#[middleware]\npub async fn second() {{}}\n"),
    )
    .map_err(|error| format!("{FILE}: {error}"))?;
    let found = handbuilt::check(&root).map_err(|error| error.to_string())?;
    let named: Vec<(PathBuf, usize, &str)> = found
        .iter()
        .map(|finding| (finding.path.clone(), finding.line, finding.rule.name()))
        .collect();
    if named == [(PathBuf::from(FILE), line, "extra")] {
        return Ok(());
    }
    Err(format!(
        "a second middleware at {FILE}:{line} is `extra`; the detector named {named:?}"
    ))
}
