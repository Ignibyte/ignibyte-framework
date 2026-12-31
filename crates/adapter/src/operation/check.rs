//! The project's own gate, `ignibyte check`, by its own release.

use std::path::Path;

use serde_json::Value;
use serde_json::json;

use crate::fault::Fault;
use crate::fault::Word;
use crate::operation::needed;
use crate::report::Diagnostic;
use crate::report::Effect;
use crate::report::Report;
use crate::request::Request;
use crate::run;
use crate::site::Site;
use crate::site::Use;
use crate::surroundings::Surroundings;
use crate::tree::Tree;

/// How the line begins that says how a check went.
const RESULT: &str = "check-result: ";

/// The most characters of what a red check said that a diagnostic keeps.
const MOST: usize = 8 * 1024;

/// One check: its name, whether it passed, and what it said.
struct Judged<'text> {
    name: &'text str,
    is_green: bool,
    said: String,
}

/// The checks that `text` tells of, in order.
fn judged(text: &str) -> Vec<Judged<'_>> {
    let mut all = Vec::new();
    let mut said = String::new();
    for line in text.lines() {
        let result = line
            .strip_prefix(RESULT)
            .and_then(|rest| rest.split_once(' '));
        match result {
            Some((name, how @ ("passed" | "failed"))) => {
                all.push(Judged {
                    name,
                    is_green: how == "passed",
                    said: std::mem::take(&mut said),
                });
            }
            // The line that names the check begins what it says.
            _ if line.starts_with("=== ") && line.ends_with(" ===") => said.clear(),
            _ => {
                said.push_str(line);
                said.push('\n');
            }
        }
    }
    all
}

/// The last characters of `text`, as many as a diagnostic keeps.
fn last(text: &str) -> String {
    let over = text.chars().count().saturating_sub(MOST);
    text.chars()
        .skip(over)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `check`.
pub(super) fn run(prefix: &Path, request: &Request, report: &mut Report) -> Result<(), Fault> {
    let project = needed(request.project.as_deref(), "project")?;
    let site = Site::open(
        prefix,
        project,
        request.engine.as_deref(),
        Use::Writes,
        report,
    )?;
    // Refuses a place of the project's that is another's, before anything writes there.
    Tree::of(site.root())?;
    let surroundings = Surroundings::of(/* is_offline */ false, site.root());
    surroundings.compiler(site.root(), report)?;
    surroundings.node(site.root(), report)?;
    let asked = ["check".to_owned()];
    let ran = site.run(&asked, &surroundings, report, Effect::Written, run::whole)?;
    let all = judged(&ran.text);
    let checks: Value = all
        .iter()
        .map(|one| json!({ "name": one.name, "passed": one.is_green }))
        .collect();
    report.result(json!({ "checks": checks }));
    let red: Vec<&str> = all
        .iter()
        .filter(|one| !one.is_green)
        .map(|one| one.name)
        .collect();
    for one in all.iter().filter(|one| !one.is_green) {
        report.diagnose(Diagnostic {
            check: Some(one.name.to_owned()),
            ..Diagnostic::error(last(&one.said))
        });
    }
    if ran.is_good() && red.is_empty() && !all.is_empty() {
        Ok(())
    } else if red.is_empty() {
        Err(Fault::new(
            Word::Failed,
            "`check` did not end as a green one does, and names no red check; what it said is \
             under `started`",
        ))
    } else {
        Err(Fault::new(
            Word::Failed,
            format!("red: {}; see `diagnostics`", red.join(", ")),
        ))
    }
}
