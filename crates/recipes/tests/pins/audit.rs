//! What the audit of an app's pages says of what a browser saw: each fault
//! planted is named, and a page with none is not.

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
    let seen: Seen = read("seen.json")?;
    let lines: String = audit::judge(&asked, &seen)
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    support::hold_text(&format!("{PLANTED}/faults.txt"), &lines)
}
