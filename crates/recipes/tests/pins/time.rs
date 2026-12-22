//! A time of day: what is no time where a spec writes one, the check of one, what a
//! feed, a seed and an action make of one, and one added to an app that is there.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::golden;
use crate::support;

/// The spec of the vehicles, in the feed's golden.
const VEHICLE: &str = "entities/vehicle.entity.toml";

/// The vehicles' own spec's line that a time is written after.
const SOLD: &str = "values = [\"available\", \"held\", \"sold\"], default = \"available\" }\n";

/// Holds each of `wanted` to be in the app's file `path`.
fn holds(app: &Path, path: &str, wanted: &[&str]) -> Result<(), String> {
    let text = fs::read_to_string(app.join(path))
        .map_err(|error| format!("cannot read {path}: {error}"))?;
    for want in wanted {
        if !text.contains(want) {
            return Err(format!("{path} has no `{want}`:\n{text}"));
        }
    }
    Ok(())
}

/// The names of the app's migrations.
fn migrations(app: &Path) -> Result<Vec<String>, String> {
    let tree = support::tree(app)?;
    let all = tree.into_keys();
    Ok(all
        .filter(|path| path.starts_with("database/migrations/"))
        .collect())
}

/// The longest identifier PostgreSQL keeps whole.
const LONGEST: usize = 63;

/// A table whose guards' names are all longer than that, and are alike until past it.
const LONG_TABLE: &str = "regional_distribution_center_delivery_appointment_windows";

/// The names of the checks the app's migrations put on its tables, in their order.
fn guards(app: &Path) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for path in migrations(app)? {
        let text = fs::read_to_string(app.join(&path))
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        for made in text.split("table.check(").skip(1) {
            let name = made.split('"').nth(1);
            names.push(
                name.ok_or_else(|| format!("{path} has a check of no name"))?
                    .to_owned(),
            );
        }
    }
    Ok(names)
}

/// `make:entity Slot` over `table`, with a time for each of `columns`.
fn slot(app: &Path, table: &str, columns: &[&str]) -> Result<(), String> {
    let fields: Vec<String> = columns.iter().map(|name| format!("{name}:time")).collect();
    let mut command = vec![
        "make:entity",
        "Slot",
        "--table",
        table,
        "--at",
        "2026_12_15_100000",
    ];
    for field in &fields {
        command.extend(["--field", field]);
    }
    support::done(app, &command)?;
    Ok(())
}

#[test]
fn a_times_guard_has_a_name_of_its_own_however_long_its_table_is() -> Result<(), String> {
    let grown = support::scratch("time-guards-grown", &support::seed())?;
    slot(&grown, LONG_TABLE, &["morning_starts", "morning_ends"])?;
    support::edit(
        &grown,
        "entities/slot.entity.toml",
        "morning_ends = { type = \"time\" }\n",
        "morning_ends = { type = \"time\" }\nmorning_ends_early = { type = \"time\", optional = true }\n",
    )?;
    support::done(&grown, &["regenerate", "--at", "2026_12_16_100000"])?;
    support::done(&grown, &["regenerate", "--check"])?;
    let names = guards(&grown)?;
    let distinct: BTreeSet<&String> = names.iter().collect();
    if names.len() != 3 || distinct.len() != 3 {
        return Err(format!("three names were wanted, each its own: {names:?}"));
    }
    let is_whole = |name: &str| {
        name.len() <= LONGEST
            && name.ends_with("_minute")
            && name
                .chars()
                .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
    };
    if let Some(name) = names.iter().find(|name| !is_whole(name)) {
        return Err(format!(
            "`{name}` is no name PostgreSQL keeps as it is written"
        ));
    }
    // The same column has the same name, made with its table or added to it later.
    let whole = support::scratch("time-guards-whole", &support::seed())?;
    slot(
        &whole,
        LONG_TABLE,
        &["morning_starts", "morning_ends", "morning_ends_early"],
    )?;
    if guards(&whole)? != names {
        return Err(format!("{:?} is not {names:?}", guards(&whole)?));
    }

    // A name that PostgreSQL keeps whole is the plain one, to the last byte.
    let (fits, over) = ("a".repeat(50), "a".repeat(51));
    let short = support::scratch("time-guards-short", &support::seed())?;
    slot(&short, "slots", &[&fits, &over])?;
    let kept = guards(&short)?;
    let [plain, cut] = kept.as_slice() else {
        return Err(format!("two names were wanted: {kept:?}"));
    };
    if *plain != format!("slots_{fits}_minute") || cut.len() != LONGEST || cut == plain {
        return Err(format!(
            "`{plain}` and `{cut}` are not one kept and one shortened"
        ));
    }
    Ok(())
}

#[test]
fn a_text_that_is_no_time_is_refused_where_a_spec_writes_one() -> Result<(), String> {
    let app = support::scratch("time-refused", &golden::golden())?;
    for (field, wanted) in [
        ("a:time=24:00", "has a `default` that a time cannot take"),
        ("a:time=9:30", "has a `default` that a time cannot take"),
        ("a:time=0930", "has a `default` that a time cannot take"),
        ("a:time=09:30:00", "has a `default` that a time cannot take"),
        ("a:time=now", "has a `default` that a time cannot take"),
        ("a:time:5", "a time takes no argument"),
        ("a:time:min(9)", "`min = 9` is no limit of one"),
        ("a:time:max(18)", "`max = 18` is no limit of one"),
        ("a:time:lower", "`lower` belongs to a string or a text"),
        ("a:time:counter", "a `counter` numbers an int"),
    ] {
        support::refused(&app, &["make:entity", "Shift", "--field", field], &[wanted])?;
    }
    support::refused(
        &app,
        &["make:entity", "Time", "--field", "a:string"],
        &["`Time`"],
    )
}

#[test]
fn a_time_names_a_check_of_a_time() -> Result<(), String> {
    let app = support::scratch("time-check", &support::folder("recipes/page/golden"))?;
    let made = |name: &'static str, of: &'static str| {
        ["make:check", name, "--about", "What is let in.", "--of", of]
    };
    for (name, of) in [("Word", "text"), ("Weekday", "date"), ("Hours", "time")] {
        support::done(&app, &made(name, of))?;
    }
    holds(
        &app,
        "src/checks/hours.rs",
        &["pub fn check(time: Time) -> Result<(), String>"],
    )?;
    for (field, wanted) in [
        ("a:time:check(Word)", "`Word`, which is of a text"),
        ("a:time:check(Weekday)", "`Weekday`, which is of a date"),
        ("a:date:check(Hours)", "`Hours`, which is of a time"),
        ("a:string:check(Hours)", "`Hours`, which is of a time"),
        (
            "a:time:check(Gone)",
            "`ignibyte make:check Gone --about … --of time` makes it",
        ),
    ] {
        support::refused(&app, &["make:form", "Visit", "--field", field], &[wanted])?;
    }
    let bare = support::scratch("time-check-no-shell", &support::seed())?;
    support::refused(&bare, &made("Hours", "time"), &["the app has no shell"])
}

#[test]
fn a_seeds_time_is_text() -> Result<(), String> {
    let app = support::scratch("time-seed", &support::folder("recipes/seed/golden"))?;
    let spec = "seeds/samples.seed.toml";
    let mut held = "starts = \"23:59\"".to_owned();
    for (given, wanted) in [
        (
            "starts = 09:30:00",
            "is a time of day, `HH:MM` as text: `\"09:30\"`",
        ),
        ("starts = \"24:00\"", "is a time of day, `HH:MM` as text"),
        ("starts = \"0930\"", "is a time of day, `HH:MM` as text"),
    ] {
        support::edit(&app, spec, &held, given)?;
        support::refused(&app, &["regenerate"], &[wanted])?;
        given.clone_into(&mut held);
    }
    Ok(())
}

#[test]
fn a_time_added_to_an_app_writes_one_migration_and_reaches_its_feed_and_its_actions()
-> Result<(), String> {
    let app = support::scratch("time-added", &support::folder("recipes/feed/golden"))?;
    let before = migrations(&app)?;
    support::edit(
        &app,
        VEHICLE,
        SOLD,
        &format!("{SOLD}shown_from = {{ type = \"time\", default = \"09:00\" }}\n"),
    )?;
    support::edit(
        &app,
        VEHICLE,
        "fields = [\"make\", \"price\", \"photos\"]",
        "fields = [\"make\", \"price\", \"shown_from\", \"photos\"]",
    )?;
    support::edit(
        &app,
        "feeds/stock.feed.toml",
        "[\"make\", \"price\"]",
        "[\"make\", \"price\", \"shown_from\"]",
    )?;
    support::done(&app, &["regenerate", "--at", "2026_12_30_100000"])?;
    support::done(&app, &["regenerate", "--check"])?;
    let made: Vec<String> = migrations(&app)?
        .into_iter()
        .filter(|path| !before.contains(path))
        .collect();
    let [migration] = made.as_slice() else {
        return Err(format!("one migration was wanted, and there are {made:?}"));
    };
    holds(
        &app,
        migration,
        &[
            "table.time(\"shown_from\").default(\"09:00\")",
            "\"vehicles_shown_from_minute\"",
        ],
    )?;
    holds(&app, "feeds/stock.xsd", &["type=\"xs:time\""])?;
    let action = |name: &'static str, rest: &[&'static str]| {
        let mut all = vec![
            "make:action",
            name,
            "--about",
            "A vehicle is shown.",
            "--on",
            "Vehicle",
            "--access",
            "admin",
            "--write",
            "Vehicle",
        ];
        all.extend(rest);
        all
    };
    for wrong in ["shown_from=now", "shown_from=24:00", "shown_from=930"] {
        support::refused(
            &app,
            &action("ShowEarly", &["--sets", wrong]),
            &["`HH:MM` for a time"],
        )?;
    }
    support::done(&app, &action("ShowEarly", &["--sets", "shown_from=08:30"]))?;
    holds(
        &app,
        "src/actions/show_early.rs",
        &["shown_from: civil::time(8, 30, 0, 0)"],
    )?;
    support::done(
        &app,
        &action(
            "ShowAt",
            &["--field", "at:time", "--sets", "shown_from={at}"],
        ),
    )?;
    holds(&app, "src/actions/show_at.rs", &["shown_from: input.at"])?;
    // A row's text may be no time.
    support::edit(
        &app,
        VEHICLE,
        "make = { type = \"string\", max = 40 }",
        "make = { type = \"time\" }",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &["field `make` changes type from `string` to `time`, which is not an alter"],
    )
}
