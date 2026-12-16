//! The planted drafts: each holds faults, and the rebuild names every one by
//! its line and gives no page.

use crate::support;

/// Holds the refusal of the planted draft `name` to the lines committed
/// beside it.
fn refused(name: &str) -> Result<(), String> {
    let draft = support::read(&format!("planted/{name}.tsx"))?;
    match ignibyte_vibe::rebuild(&draft, "Planted") {
        Ok(rebuilt) => Err(format!(
            "planted/{name}.tsx was rebuilt, and must be refused: {}",
            rebuilt.title
        )),
        Err(faults) => {
            let lines: String = faults.iter().map(|fault| format!("{fault}\n")).collect();
            support::hold(&format!("planted/{name}.faults"), &lines)
        }
    }
}

#[test]
fn what_a_page_may_not_do_is_refused_by_line() -> Result<(), String> {
    refused("behavior")
}

#[test]
fn what_the_library_has_not_is_refused_by_line() -> Result<(), String> {
    refused("markup")
}

#[test]
fn a_component_that_makes_what_the_library_has_is_refused() -> Result<(), String> {
    refused("component")
}

#[test]
fn an_icon_lucide_has_not_is_refused_by_line() -> Result<(), String> {
    refused("icon")
}

#[test]
fn a_page_without_its_title_is_refused() -> Result<(), String> {
    refused("untitled")
}

#[test]
fn a_file_that_is_no_draft_is_refused() -> Result<(), String> {
    for name in ["broken", "pageless"] {
        refused(name)?;
    }
    Ok(())
}
