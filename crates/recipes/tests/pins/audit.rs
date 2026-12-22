//! What the audit of an app's pages asks for and what it says of what a browser saw:
//! each identity has its due at each page, each fault planted is named, and an answer
//! with none is not.

use ignibyte_recipes::audit;
use ignibyte_recipes::audit::Asked;
use ignibyte_recipes::audit::Seen;
use serde::de::DeserializeOwned;

use crate::support;

/// The planted audit's folder.
const PLANTED: &str = "planted/audit";

/// The file `name` of the planted audit, read as a `T`.
fn read<T: DeserializeOwned>(name: &str) -> Result<T, String> {
    let path = support::folder(&format!("{PLANTED}/{name}"));
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("{name}: {error}"))
}

#[test]
fn each_fault_of_the_planted_golden_is_named_and_no_other() -> Result<(), String> {
    let asked: Asked = read("asked.json")?;
    let seen: Vec<Seen> = read("seen.json")?;
    let lines: String = audit::judge(&asked, &seen)
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    support::hold_text(&format!("{PLANTED}/faults.txt"), &lines)
}

#[test]
fn each_identity_is_due_what_the_surface_and_the_marks_of_the_app_say() -> Result<(), String> {
    // One app has roles, a home of its own and a page for guests; the other has none of them.
    for app in ["app", "plain"] {
        let folder = support::folder(&format!("{PLANTED}/{app}"));
        let expected = audit::expected(&folder).map_err(|error| format!("{app}: {error}"))?;
        let lines: String = expected.iter().map(|one| format!("{one}\n")).collect();
        support::hold_text(&format!("{PLANTED}/{app}/due.txt"), &lines)?;
    }
    Ok(())
}
