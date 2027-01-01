//! Two live blocks and a live panel: their golden, the stream and the triggers they
//! bring, and what is refused of what a live part reads.

use std::path::PathBuf;

use crate::support;

/// The golden: the dashboard's, with a live block for a role, one for whoever is
/// signed in, and a dashboard with a live panel.
fn golden() -> PathBuf {
    support::folder("recipes/block/live")
}

/// A block that counts the incidents, read again as they are written.
const BLOCK: &[&str] = &[
    "make:block",
    "OpenIncidents",
    "--about",
    "How many incidents are open, as they come.",
    "--region",
    "aside",
    "--on",
    "/insight",
    "--access",
    "admin",
    "--live",
    "Incident",
    "--at",
    "2026_12_22_100000",
];

/// A block for whoever is signed in, which asks for no role.
const ANYONE_SIGNED_IN: &[&str] = &[
    "make:block",
    "NoticeCount",
    "--about",
    "How many notices there are, as they come.",
    "--region",
    "aside",
    "--on",
    "/account",
    "--access",
    "user",
    "--live",
    "Notice",
    "--at",
    "2026_12_22_100100",
];

/// A dashboard with a live panel.
const WATCH: &[&str] = &[
    "make:dashboard",
    "Watch",
    "--access",
    "admin",
    "--panel",
    "incidents count of Incident live",
];

#[test]
fn the_live_blocks_and_panel_match_their_golden() -> Result<(), String> {
    let app = support::scratch("live-golden", &support::folder("recipes/dashboard/golden"))?;
    support::done(&app, BLOCK)?;
    support::done(&app, ANYONE_SIGNED_IN)?;
    support::done(&app, WATCH)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What a live block is refused for: its `--live`, and what the refusal says.
const REFUSALS: [(&[&str], &str); 2] = [
    (
        &["--live", "Nothing"],
        "`live` names `Nothing`, which is no entity of the app's",
    ),
    (
        &["--live", "Incident", "--live", "Incident"],
        "`live` names `Incident` twice",
    ),
];

#[test]
fn a_live_part_that_reads_no_entity_of_the_app_is_refused() -> Result<(), String> {
    let app = support::scratch("live-refused", &golden())?;
    for (rest, says) in REFUSALS {
        let mut arguments = vec![
            "make:block",
            "Other",
            "--about",
            "Another block.",
            "--region",
            "aside",
            "--on",
            "/insight",
        ];
        arguments.extend(rest);
        support::refused(&app, &arguments, &[says])?;
    }
    let module = support::scratch("live-module", &support::folder("recipes/module/golden"))?;
    let book = [
        "make:block",
        "Books",
        "--about",
        "The books.",
        "--region",
        "aside",
        "--on",
        "*",
        "--live",
        "Book",
    ];
    support::refused(
        &module,
        &book,
        &["`live` names `Book`, which is no entity of the app's"],
    )
}
