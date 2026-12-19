//! The `export` recipe: its golden, and what it refuses.

use std::path::PathBuf;

use crate::support;

/// The golden: the dashboard recipe's, with an inbox and an export of two of its
/// panels.
fn golden() -> PathBuf {
    support::folder("recipes/export/golden")
}

/// What keeps a notice in the inbox, where an export says it is ready.
const INBOX: &[&str] = &[
    "make:notification",
    "Alert",
    "--about",
    "Something an admin should look at.",
    "--via",
    "app",
    "--at",
    "2026_12_19_120000",
];

/// The incidents of this month and what they cost each month of the range, kept
/// for a month.
const EXPORT: &[&str] = &[
    "make:export",
    "InsightReport",
    "--about",
    "The incidents and their cost, for a spreadsheet.",
    "--from",
    "insight",
    "--panel",
    "incidents",
    "--panel",
    "chosen_cost",
    "--label",
    "Download CSV",
    "--keep",
    "30",
    "--at",
    "2026_12_19_120100",
];

#[test]
fn the_export_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch(
        "export-golden",
        &support::folder("recipes/dashboard/golden"),
    )?;
    support::done(&app, INBOX)?;
    support::done(&app, EXPORT)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// `make:export Other` with `more`.
fn other(more: &[&'static str]) -> Vec<&'static str> {
    let mut out = vec!["make:export", "Other", "--about", "x"];
    out.extend(more);
    out
}

#[test]
fn an_export_of_what_there_is_not_is_refused() -> Result<(), String> {
    let bare = support::scratch(
        "export-no-inbox",
        &support::folder("recipes/dashboard/golden"),
    )?;
    support::refused(
        &bare,
        &other(&["--from", "insight"]),
        &["the app has no inbox, where an export says it is ready"],
    )?;
    let app = support::scratch("export-refused", &golden())?;
    let refusals: [(&[&str], &str); 7] = [
        (
            &["--from", "nothing"],
            "`from` is `nothing`, and the app has no such dashboard; it has `insight`",
        ),
        (
            &["--from", "insight", "--panel", "lost"],
            "`panels` names `lost`, which `insight` has not",
        ),
        (
            &["--from", "insight", "--panel", "cost", "--panel", "cost"],
            "`panels` names `cost` twice",
        ),
        (
            &["--from", "insight", "--keep", "0"],
            "a file is kept 1 to 365 days",
        ),
        (
            &["--from", "insight", "--keep", "400"],
            "a file is kept 1 to 365 days",
        ),
        (
            &["--from", "insight", "--keep", "week"],
            "`--keep week` is no number of days",
        ),
        (&["--from", "insight", "--label", " "], "`label` is empty"),
    ];
    for (more, wanted) in refusals {
        support::refused(&app, &other(more), &[wanted])?;
    }
    support::refused(
        &app,
        &[
            "make:export",
            "InsightReport",
            "--about",
            "x",
            "--from",
            "insight",
        ],
        &["exports/insight_report.export.toml"],
    )
}
