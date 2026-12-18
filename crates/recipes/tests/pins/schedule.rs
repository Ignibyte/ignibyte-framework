//! A job on a schedule and a notification kept in the app: their golden, the
//! inbox they bring, and what is refused of a schedule and of a channel.

use std::path::PathBuf;

use crate::support;

/// The golden: the feed's, with a job on a schedule and two notifications kept
/// in the inbox, one mailed too.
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
    support::done(&app, STALE)?;
    support::done(&app, DROPPED)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What a part is refused for: the rest of what `make:<kind> Other` is given,
/// and what the refusal says.
const REFUSALS: [(&str, &[&str], &str); 8] = [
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
