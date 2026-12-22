//! The `entity` recipe's goldens: what its commands write into the seed,
//! byte for byte.

use std::path::PathBuf;

use crate::support;

/// `make:entity` for `Note`, the ticket's own entity.
pub(crate) const NOTE: &[&str] = &[
    "make:entity",
    "Note",
    "--field",
    "title:string",
    "--field",
    "body:text",
    "--field",
    "owner:reference:User",
    "--owner",
    "owner",
    "--about",
    "A note a user keeps.",
    "--at",
    "2026_12_14_120000",
];

/// `make:entity` for `Sample`, which has a field of every type.
pub(crate) const SAMPLE: &[&str] = &[
    "make:entity",
    "Sample",
    "--field",
    "label:string:120",
    "--field",
    "notes:text:optional",
    "--field",
    "quantity:int=1",
    "--field",
    "total_cents:bigint",
    "--field",
    "amount:decimal:12,2",
    "--field",
    "active:bool=true",
    "--field",
    "due:date:optional",
    "--field",
    "starts:time:optional",
    "--field",
    "sent_at:datetime:optional",
    "--field",
    "status:enum:draft,sent,paid=draft",
    "--field",
    "note:reference:Note,cascade",
    "--field",
    "data:json",
    "--index",
    "status,due",
    "--unique",
    "label",
    "--about",
    "One field of every type.",
    "--at",
    "2026_12_14_120100",
];

/// The golden of the two commands on the seed.
pub(crate) fn golden() -> PathBuf {
    support::folder("recipes/entity/golden")
}

#[test]
fn the_entity_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("golden", &support::seed())?;
    support::done(&app, NOTE)?;
    support::done(&app, SAMPLE)?;
    support::hold(&golden(), &app)
}

#[test]
fn an_altered_spec_matches_the_alter_golden() -> Result<(), String> {
    // Made from the seed, not copied from the golden, so `just goldens`
    // can write both goldens in one run.
    let app = support::scratch("alter", &support::seed())?;
    support::done(&app, NOTE)?;
    support::done(&app, SAMPLE)?;
    // The overlay is `sample.entity.toml` with a field dropped, two added,
    // two changed and an index replaced.
    support::copy(&support::folder("recipes/entity/alter/overlay"), &app)?;
    support::done(
        &app,
        &["regenerate", "--allow-drop", "--at", "2026_12_14_130000"],
    )?;
    support::hold(&support::folder("recipes/entity/alter/golden"), &app)
}
