//! A seed: its golden, a user's notes and samples of every type that refer to
//! them, and what is refused of one: no entity, a field that cannot find a
//! row, an owner missing or out of place, and a row whose value does not fit.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The golden: the entity golden's, with a seed of notes and one of samples.
fn golden() -> PathBuf {
    support::folder("recipes/seed/golden")
}

/// A user's notes, found by their title.
const NOTES: &[&str] = &[
    "make:seed",
    "Notes",
    "--about",
    "A user's notes, to try the app with.",
    "--entity",
    "Note",
    "--by",
    "title",
    "--owner",
    "pat@example.test",
];

/// Samples of every type, found by their label.
const SAMPLES: &[&str] = &[
    "make:seed",
    "Samples",
    "--about",
    "A sample of every type, each of a note.",
    "--entity",
    "Sample",
    "--by",
    "label",
];

/// The spec of the notes.
const NOTES_SPEC: &str = "seeds/notes.seed.toml";

/// The spec of the samples.
const SAMPLES_SPEC: &str = "seeds/samples.seed.toml";

/// A second note, written into its spec.
const NOTE: &str = "\n[[row]]\ntitle = \"Shopping\"\nbody = \"Milk and bread.\"\n";

/// Two samples more, of every value a seed takes.
const MORE: &str = "
[[row]]
label = \"Every type\"
notes = \"With a note.\"
quantity = 3
total_cents = 12345
amount = \"99.50\"
active = false
due = \"today-30\"
starts = \"23:59\"
sent_at = \"2026-03-01T09:30:00Z\"
status = \"paid\"
note = \"Shopping\"
data = { tags = [\"a\", \"b\"], count = 2 }

[[row]]
label = \"Later\"
total_cents = 7
amount = 12
due = \"2026-02-28\"
note = \"Title 1\"
data = []
";

/// Adds `text` at the end of the app's file `path`.
fn append(app: &Path, path: &str, text: &str) -> Result<(), String> {
    let file = app.join(path);
    let mut held =
        fs::read_to_string(&file).map_err(|error| format!("cannot read {path}: {error}"))?;
    held.push_str(text);
    fs::write(&file, held).map_err(|error| format!("cannot write {path}: {error}"))
}

/// The app with both seeds and their rows.
fn seeded(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &support::folder("recipes/entity/golden"))?;
    support::done(&app, NOTES)?;
    append(&app, NOTES_SPEC, NOTE)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, SAMPLES)?;
    append(&app, SAMPLES_SPEC, MORE)?;
    support::done(&app, &["regenerate"])?;
    Ok(app)
}

#[test]
fn the_seed_recipe_matches_its_golden() -> Result<(), String> {
    let app = seeded("seed-golden")?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What `make:seed Other` is refused for: the rest of what it is given, and
/// what the refusal says.
const REFUSED: [(&[&str], &str); 7] = [
    (
        &["--entity", "Nope", "--by", "title"],
        "`--entity Nope` is no entity",
    ),
    (
        &["--entity", "Sample", "--by", "nope"],
        "`by` names `nope`, which is no field of `Sample`",
    ),
    (
        &["--entity", "Sample", "--by", "notes"],
        "`by` names `notes`: a row is found by a required",
    ),
    (
        &["--entity", "Sample", "--by", "data"],
        "`by` names `data`: a row is found by a required",
    ),
    (
        &["--entity", "Note", "--by", "title"],
        "`owner` is the email of the user whose rows they are",
    ),
    (
        &[
            "--entity",
            "Sample",
            "--by",
            "label",
            "--owner",
            "pat@example.test",
        ],
        "`Sample` has no `owner`",
    ),
    (
        &["--entity", "Sample", "--by", "label", "--owner", "pat"],
        "`owner = \"pat\"` is no email",
    ),
];

/// A row added to the samples' spec, and what `regenerate --check` says of it.
const UNFIT: [(&str, &str); 11] = [
    (
        "label = \"A\"\nquantity = \"x\"",
        "`quantity` is a whole number",
    ),
    (
        "label = \"A\"\nstatus = \"gone\"",
        "`status` is one of `draft`, `sent`, `paid`",
    ),
    (
        "label = \"A\"\namount = \"1.234\"",
        "`amount` has more than its 2 digits after the point",
    ),
    ("label = \"A\"\ndue = \"2026-02-30\"", "`due` is a date"),
    (
        "label = \"A\"\nsent_at = \"yesterday\"",
        "`sent_at` is a moment in UTC",
    ),
    (
        "label = \"A\"\nnote = \"Nobody\"",
        "`note` names `Nobody`, which is the `title` of no row",
    ),
    (
        "label = \"A\"\nshade = \"red\"",
        "`shade` is no field of `Sample`",
    ),
    (
        "label = \"Every type\"",
        "an earlier row has the same `by` values",
    ),
    (
        "notes = \"No label.\"",
        "it gives no `label`, which `by` names",
    ),
    (
        "label = \"A\"\nquantity = 3000000000",
        "`quantity` is too large for an `int`",
    ),
    (
        "label = \"A\"\ndata = 1\nid = 4",
        "`id` is no field of `Sample`",
    ),
];

#[test]
fn a_seed_whose_rows_do_not_fit_is_refused() -> Result<(), String> {
    let app = seeded("seed-refused")?;
    for (rest, says) in REFUSED {
        let mut arguments = vec!["make:seed", "Other", "--about", "Another seed."];
        arguments.extend(rest);
        support::refused(&app, &arguments, &[says])?;
    }
    support::refused(
        &app,
        &[
            "make:seed",
            "Database",
            "--about",
            "Laravel's own.",
            "--entity",
            "Sample",
            "--by",
            "label",
        ],
        &["`Database` names a seeder that is not the seed's"],
    )?;
    let held = fs::read_to_string(app.join(SAMPLES_SPEC))
        .map_err(|error| format!("cannot read {SAMPLES_SPEC}: {error}"))?;
    for (row, says) in UNFIT {
        append(&app, SAMPLES_SPEC, &format!("\n[[row]]\n{row}\n"))?;
        support::refused(&app, &["regenerate", "--check"], &[says])?;
        fs::write(app.join(SAMPLES_SPEC), &held)
            .map_err(|error| format!("cannot write {SAMPLES_SPEC}: {error}"))?;
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}
