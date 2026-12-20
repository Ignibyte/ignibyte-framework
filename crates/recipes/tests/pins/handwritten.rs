//! `ignibyte handwritten`, which holds each seam to what its recipe writes, and
//! what a Markdown file at an app's top is to a run.

use std::fs;

use rustal_wf::Area;

use crate::support;

#[test]
fn handwritten_counts_the_lines_written_into_a_seam_and_no_more() -> Result<(), String> {
    let app = support::scratch("handwritten", &support::folder("recipes/page/golden"))?;
    support::done(&app, &["make:page", "Rota"])?;
    support::done(
        &app,
        &[
            "make:check",
            "Postcode",
            "--about",
            "A postcode of the business",
        ],
    )?;
    let check = app.join("src/checks/postcode.rs");
    let row = "| `src/checks/postcode.rs` | `check` |";
    let before = support::done(&app, &["handwritten"])?.stdout;
    if before.contains(row) {
        return Err(format!(
            "a seam as its recipe wrote it is counted as written by hand:\n{before}"
        ));
    }
    let mut text =
        fs::read_to_string(&check).map_err(|error| format!("{}: {error}", check.display()))?;
    text.push_str("// one\n// two\n\n// three\n");
    fs::write(&check, text).map_err(|error| format!("{}: {error}", check.display()))?;
    let after = support::done(&app, &["handwritten"])?.stdout;
    let counted = format!("{row} 3 |");
    let handler = "`src/http/handlers/rota.rs`";
    if after.contains(&counted) && !after.contains(handler) && after.contains("## The specs") {
        Ok(())
    } else {
        Err(format!(
            "three lines written into the check should be counted, and the page's handler, as its \
             recipe wrote it, should not be:\n{after}"
        ))
    }
}

#[test]
fn a_markdown_file_at_an_apps_top_is_prose_but_the_clients_rules() -> Result<(), String> {
    let cases = [
        ("HANDWRITTEN.md", Area::Prose),
        ("NOTES.MD", Area::Prose),
        ("README.md", Area::Prose),
        ("GAPS.md", Area::Prose),
        ("docs/guide.md", Area::Prose),
        ("AGENTS.md", Area::Ruler),
        ("CLAUDE.md", Area::Ruler),
        ("src/notes.md", Area::App),
        ("product/notes.md", Area::Model),
        ("HANDWRITTEN.txt", Area::App),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter(|(path, area)| Area::of(path) != *area)
        .map(|(path, area)| format!("{path}: {:?}, not {area:?}", Area::of(path)))
        .collect();
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}
