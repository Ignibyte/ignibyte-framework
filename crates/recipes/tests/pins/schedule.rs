//! A job on a schedule and a notification kept in the app: their golden, the
//! inbox they bring, and what is refused of a schedule and of a channel.

use std::path::{Path, PathBuf};

use crate::support;

/// The golden: the feed's, with a job on a schedule in UTC, one in a zone, and two
/// notifications kept in the inbox, one mailed too.
fn golden() -> PathBuf {
    support::folder("recipes/notification/inbox")
}

/// A job the clock queues each Monday morning.
const SWEEP: &[&str] = &[
    "make:job",
    "SweepStock",
    "--about",
    "Tells each Monday which vehicles have not sold in a month.",
    "--schedule",
    "weekly on Monday at 08:30",
    "--at",
    "2026_12_21_100000",
];

/// A job queued each evening by Chicago's clocks.
const COUNT: &[&str] = &[
    "make:job",
    "CountSales",
    "--about",
    "Counts the day's sales as the lot closes.",
    "--schedule",
    "daily at 18:00 America/Chicago",
];

/// A notification mailed and kept in the app.
const STALE: &[&str] = &[
    "make:notification",
    "StaleStock",
    "--about",
    "A vehicle that has not sold in a month.",
    "--via",
    "mail,app",
    "--at",
    "2026_12_21_100100",
];

/// A notification kept in the app alone, which has no mail.
const DROPPED: &[&str] = &[
    "make:notification",
    "PriceDropped",
    "--about",
    "A vehicle's price went down.",
    "--via",
    "app",
];

#[test]
fn the_schedule_and_the_inbox_match_their_golden() -> Result<(), String> {
    let app = support::scratch("schedule-golden", &support::folder("recipes/feed/golden"))?;
    support::done(&app, SWEEP)?;
    support::done(&app, COUNT)?;
    support::done(&app, STALE)?;
    support::done(&app, DROPPED)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What a part is refused for: the rest of what `make:<kind> Other` is given,
/// and what the refusal says.
const REFUSALS: [(&str, &[&str], &str); 17] = [
    (
        "job",
        &["--schedule", "every 7 minutes"],
        "`every 7 minutes` is no schedule",
    ),
    (
        "job",
        &["--schedule", "daily at 25:00"],
        "`daily at 25:00` is no schedule",
    ),
    (
        "job",
        &["--schedule", "daily at 7:00"],
        "`daily at 7:00` is no schedule",
    ),
    (
        "job",
        &["--schedule", "hourly at 60"],
        "`hourly at 60` is no schedule",
    ),
    (
        "job",
        &["--schedule", "weekly on Funday at 07:00"],
        "is no schedule",
    ),
    (
        "job",
        &["--schedule", "monthly on 1 at 07:00"],
        "`weekly on <day> at <hh:mm>`",
    ),
    (
        "job",
        &["--schedule", "daily at 18:00 America/Chicgo"],
        "`America/Chicgo` is no zone",
    ),
    (
        "job",
        &["--schedule", "daily at 18:00 america/chicago"],
        "`america/chicago` is no zone",
    ),
    (
        "job",
        &["--schedule", "weekly on Monday at 18:00 CST"],
        "`CST` is no zone",
    ),
    (
        "job",
        &["--schedule", "daily at 18:00 -06:00"],
        "`-06:00` is no zone",
    ),
    (
        "job",
        &["--schedule", "daily at 18:00 Etc/Unknown"],
        "`Etc/Unknown` is no zone",
    ),
    (
        "job",
        &["--schedule", "daily at 18:00 America/Chicago now"],
        "is no schedule",
    ),
    (
        "job",
        &["--schedule", "daily at 25:00 America/Chicago"],
        "is no schedule",
    ),
    (
        "job",
        &["--schedule", "hourly at 00 America/Chicago"],
        "a zone goes with `daily` and `weekly` alone",
    ),
    (
        "job",
        &["--schedule", "every 15 minutes America/Chicago"],
        "a zone goes with `daily` and `weekly` alone",
    ),
    (
        "notification",
        &["--via", "sms"],
        "`via = \"sms\"` names no channels",
    ),
    (
        "notification",
        &["--via", "mail,mail"],
        "`via = \"mail,mail\"` names no channels",
    ),
];

#[test]
fn a_schedule_or_a_channel_that_is_none_is_refused() -> Result<(), String> {
    let app = support::scratch("schedule-refused", &golden())?;
    for (kind, rest, says) in REFUSALS {
        let command = format!("make:{kind}");
        let mut arguments = vec![command.as_str(), "Other", "--about", "Another part."];
        arguments.extend(rest);
        support::refused(&app, &arguments, &[says])?;
    }
    Ok(())
}

/// The golden's job in UTC, by its spec.
const SWEEP_SPEC: &str = "parts/sweep_stock.job.toml";

/// The golden's job in a zone, by its spec.
const COUNT_SPEC: &str = "parts/count_sales.job.toml";

/// What only an app with a job in a zone has.
const ZONED: &str = "src/jobs/schedule/zoned.rs";

#[test]
fn a_schedule_moves_to_a_zone_and_back_by_its_spec() -> Result<(), String> {
    let app = support::scratch("schedule-moved", &golden())?;
    let zone = "18:00 America/Chicago";
    support::edit(&app, COUNT_SPEC, zone, "18:00 UTC")?;
    support::done(&app, &["regenerate"])?;
    if app.join(ZONED).exists() {
        return Err(format!("no job is in a zone, and `{ZONED}` is still there"));
    }
    support::edit(&app, COUNT_SPEC, "18:00 UTC", zone)?;
    let (utc, sunday) = ("Monday at 08:30", "sunday at 08:30 Europe/London");
    support::edit(&app, SWEEP_SPEC, utc, sunday)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::edit(&app, SWEEP_SPEC, sunday, utc)?;
    support::done(&app, &["regenerate"])?;
    let differences = support::differences(&support::tree(&golden())?, &support::tree(&app)?);
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n"))
    }
}

/// The text of the file `path` of `app`.
fn text(app: &Path, path: &str) -> Result<String, String> {
    std::fs::read_to_string(app.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

#[test]
fn a_schedule_writes_over_no_job_of_the_apps() -> Result<(), String> {
    let at = ["--at", "2026_12_21_100000"];
    let app = support::scratch("schedule-taken", &support::folder("recipes/feed/golden"))?;
    support::done(&app, &["make:job", "Runs", "--about", "Runs a report."])?;
    let seam = "src/jobs/runs.rs";
    let body = "        // The app's own.\n        Ok(())";
    support::edit(&app, seam, "        Ok(())", body)?;
    // With no job on a schedule, the name is as good as any.
    support::done(&app, &["make:job", "Later", "--about", "Runs later."])?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    let held = text(&app, seam)?;
    let taken = "needs `src/jobs/runs.rs`, which is the job `Runs`'s";
    support::refused(&app, SWEEP, &[taken])?;
    let spec = "parts/later.job.toml";
    let about = "about = \"Runs later.\"\n";
    let due = format!("{about}schedule = \"daily at 07:00\"\n");
    support::edit(&app, spec, about, &due)?;
    support::refused(&app, &["regenerate"], &[taken])?;
    support::edit(&app, spec, &due, about)?;
    support::done(&app, &["regenerate", "--check"])?;
    if text(&app, seam)? != held {
        return Err(format!("`{seam}` is the app's, and was written over"));
    }
    let spec = "parts/runs.job.toml";
    support::edit(
        &app,
        spec,
        "about = \"Runs a report.\"\n",
        "about = \"Runs a report.\"\nschedule = \"daily at 07:00 Asia/Tokyo\"\n",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &["needs `src/jobs/runs.rs`, which is the job `Runs`'s"],
    )?;

    let app = support::scratch("schedule-beside", &support::folder("recipes/feed/golden"))?;
    support::done(&app, &["make:job", "Zoned", "--about", "Marks each zone."])?;
    let seam = "src/jobs/zoned.rs";
    let body = "        // The app's own.\n        Ok(())";
    support::edit(&app, seam, "        Ok(())", body)?;
    support::done(&app, &[COUNT, &at].concat())?;
    support::done(&app, &["regenerate", "--check"])?;
    if !text(&app, seam)?.contains("// The app's own.") {
        return Err(format!("`{seam}` is the app's, and was written over"));
    }

    let app = support::scratch("schedule-owned", &golden())?;
    let line = "// @generated by `ignibyte make:job` (recipe `job`). Never edit this file: \
                `ignibyte regenerate` rewrites it.\n";
    support::edit(&app, ZONED, line, "// By hand.\n")?;
    support::refused(
        &app,
        &["regenerate"],
        &["`src/jobs/schedule/zoned.rs` is the app's, with no `@generated` line"],
    )
}

/// The app's migrations, by their files' names.
fn migrations(app: &Path) -> Result<support::Tree, String> {
    support::tree(&app.join("database/migrations"))
}

/// Deletes each of `paths` of `app`.
fn delete(app: &Path, paths: &[&str]) -> Result<(), String> {
    for path in paths {
        std::fs::remove_file(app.join(path))
            .map_err(|error| format!("cannot delete {path}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_schedule_that_comes_again_has_the_migration_it_had() -> Result<(), String> {
    let app = support::scratch("schedule-again", &golden())?;
    let held = migrations(&app)?;
    delete(
        &app,
        &[
            SWEEP_SPEC,
            "src/jobs/sweep_stock.rs",
            COUNT_SPEC,
            "src/jobs/count_sales.rs",
        ],
    )?;
    support::done(&app, &["regenerate"])?;
    let again = [
        "make:job",
        "Sweep",
        "--about",
        "Sweeps the lot.",
        "--schedule",
        "daily at 07:00",
    ];
    support::done(&app, &again)?;
    support::done(&app, &["regenerate", "--check"])?;
    let differences = support::differences(&held, &migrations(&app)?);
    if differences.is_empty() {
        Ok(())
    } else {
        Err(differences.join("\n"))
    }
}

/// What the golden's two notifications kept in the app are.
const KEPT: [&str; 5] = [
    "parts/price_dropped.notification.toml",
    "src/notifications/price_dropped.rs",
    "parts/stale_stock.notification.toml",
    "src/notifications/stale_stock.rs",
    "resources/views/mail/stale-stock.html",
];

#[test]
fn an_inbox_that_comes_again_has_the_migrations_it_had() -> Result<(), String> {
    for is_older in [false, true] {
        let app = support::scratch("inbox-again", &golden())?;
        if is_older {
            delete(&app, &[BODY])?;
        }
        let held = migrations(&app)?;
        delete(&app, &KEPT)?;
        support::done(&app, &["regenerate"])?;
        if app.join("src/inbox/mod.rs").exists() {
            return Err("no notification is kept in the app, and its inbox is there".to_owned());
        }
        support::done(
            &app,
            &[
                "make:notification",
                "Again",
                "--about",
                "Again.",
                "--via",
                "app",
            ],
        )?;
        support::done(&app, &["regenerate", "--check"])?;
        // An older inbox has the table alone, and is given the column.
        let mut now = migrations(&app)?;
        let new: Vec<String> = now
            .keys()
            .filter(|name| !held.contains_key(*name))
            .cloned()
            .collect();
        let is_right = match new.as_slice() {
            [] => !is_older,
            [one] => {
                is_older
                    && one.ends_with("_add_body_to_inbox_items_table.rs")
                    && held.keys().all(|name| name < one)
            }
            _ => false,
        };
        for name in &new {
            now.remove(name);
        }
        if !is_right || now != held {
            return Err(format!(
                "with the body's migration gone: {is_older}, the new migrations are {new:?}, and \
                 the old are changed: {:?}",
                support::differences(&held, &now)
            ));
        }
        for (path, line) in [
            ("src/page/nav.rs", "/inbox"),
            ("src/lib.rs", "pub mod inbox;"),
            ("src/routes/web.rs", "inbox::routes(route)"),
        ] {
            if !text(&app, path)?.contains(line) {
                return Err(format!("`{path}` has not `{line}`, and the inbox is back"));
            }
        }
    }
    Ok(())
}

/// The migration of a notice's body in the golden, which an older inbox lacks.
const BODY: &str = "database/migrations/2026_12_21_100101_add_body_to_inbox_items_table.rs";

/// The migration of a notice's key in the golden, which a less old one lacks.
const KEY: &str = "database/migrations/2026_12_21_100102_add_key_to_inbox_items_table.rs";

#[test]
fn an_inbox_without_a_column_that_came_later_is_given_it() -> Result<(), String> {
    let cases: [(&str, &[(&str, &str)]); 2] = [
        ("schedule-key", &[(KEY, "key")]),
        ("schedule-body", &[(BODY, "body"), (KEY, "key")]),
    ];
    for (name, lacking) in cases {
        let app = support::scratch(name, &golden())?;
        let paths: Vec<&str> = lacking.iter().map(|(path, _)| *path).collect();
        delete(&app, &paths)?;
        let said: Vec<String> = lacking
            .iter()
            .map(|(_, column)| {
                format!("missing the migration of `inbox_items.{column}` (recipe `notification`)")
            })
            .collect();
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        support::refused(&app, &["regenerate", "--check"], &said)?;
        let run = support::done(&app, &["regenerate"])?;
        let written: Vec<&str> = run
            .stdout
            .lines()
            .filter(|line| line.ends_with("_to_inbox_items_table.rs (once)"))
            .collect();
        let is_in_order = written.len() == lacking.len()
            && written
                .iter()
                .zip(lacking)
                .all(|(line, (_, column))| line.contains(&format!("_add_{column}_to_")));
        if !is_in_order {
            return Err(format!(
                "`ignibyte regenerate` must write the migration of each column of {lacking:?}, in \
                 that order; it says: {}",
                run.stdout
            ));
        }
        support::done(&app, &["regenerate", "--check"])?;
    }
    Ok(())
}

/// The golden's migration of the job a claim was queued as, which an app whose
/// schedule is older lacks.
const QUEUED: &str = "database/migrations/2026_12_21_100001_add_queued_id_to_job_runs_table.rs";

/// The one migration `app` has beside `held`, which are as they were.
fn added(app: &Path, held: &support::Tree) -> Result<String, String> {
    let mut now = migrations(app)?;
    let new: Vec<String> = now
        .keys()
        .filter(|name| !held.contains_key(*name))
        .cloned()
        .collect();
    let [one] = new.as_slice() else {
        return Err(format!("the new migrations are {new:?}, not one"));
    };
    now.remove(one);
    if now == *held {
        Ok(one.clone())
    } else {
        Err(support::differences(held, &now).join("\n"))
    }
}

#[test]
fn an_older_schedule_is_given_the_job_a_claim_was_queued_as() -> Result<(), String> {
    let later = [
        "make:job",
        "Later",
        "--about",
        "Runs later.",
        "--schedule",
        "daily at 07:00",
    ];
    // By `regenerate`, or by the next job on a schedule, whose `runs.rs` reads it.
    for by in [&["regenerate"][..], &later[..]] {
        let app = support::scratch("schedule-queued", &golden())?;
        delete(&app, &[QUEUED])?;
        let held = migrations(&app)?;
        support::refused(
            &app,
            &["regenerate", "--check"],
            &["missing the migration of `job_runs.queued_id` (recipe `job`)"],
        )?;
        support::done(&app, by)?;
        let one = added(&app, &held)?;
        if !one.ends_with("_add_queued_id_to_job_runs_table.rs")
            || held.keys().any(|name| *name >= one)
        {
            return Err(format!("`{one}` is not the migration, after every other"));
        }
        support::done(&app, &["regenerate", "--check"])?;
        let written = migrations(&app)?;
        support::done(&app, &["regenerate"])?;
        if migrations(&app)? != written {
            return Err("a second `regenerate` wrote a migration again".to_owned());
        }
    }
    Ok(())
}

#[test]
fn an_app_with_no_schedule_has_no_migration_of_one() -> Result<(), String> {
    let app = support::scratch("schedule-none", &support::folder("recipes/feed/golden"))?;
    let held = migrations(&app)?;
    support::done(&app, &["make:job", "Later", "--about", "Runs later."])?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    if migrations(&app)? == held {
        Ok(())
    } else {
        Err("a job on no schedule brought a migration".to_owned())
    }
}
