//! A notification whose spec declares its words: their golden, and what is
//! refused of them.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the inbox's, with three notifications whose words are
/// declared, one mailed and kept, one kept, and one mailed to an address.
fn golden() -> PathBuf {
    support::folder("recipes/notification/words")
}

/// A notification mailed and kept, of a number, a list and an optional text.
const AGED: &[&str] = &[
    "make:notification",
    "StockAged",
    "--about",
    "The vehicles that have not sold in a month.",
    "--via",
    "mail,app",
    "--field",
    "count:number",
    "--field",
    "names:lines",
    "--field",
    "note:text?",
];

/// A notification kept in the inbox alone, with two optional texts.
const CUT: &[&str] = &[
    "make:notification",
    "PriceCut",
    "--about",
    "A vehicle's price went down.",
    "--via",
    "app",
    "--field",
    "price:text",
    "--field",
    "was:text?",
    "--field",
    "reason:text?",
];

/// A notification mailed to someone with no account, with its own subject.
const WELCOME: &[&str] = &[
    "make:notification",
    "Welcome",
    "--about",
    "A visitor who asked is welcomed.",
    "--to",
    "address",
    "--subject",
    "Welcome, & thank you",
    "--field",
    "first:text",
];

/// The words each spec is then given, in place of what `make:notification`
/// wrote: the file, and the text replaced.
const WORDS: [(&str, &str, &str); 3] = [
    (
        "parts/stock_aged.notification.toml",
        "[notice]\nsays = [\"Count: {count}\", \"{names}\", \"Note: {note}\"]\n",
        "[notice]\ntitle = \"{count} vehicles aged\"\nsays = [\"Note: {note}\"]\nlink = \
         \"/vehicles?aged={count}\"\n",
    ),
    (
        "parts/stock_aged.notification.toml",
        "says = [\"Count: {count}\", \"{names}\", \"Note: {note}\"]\n",
        "says = [\"{count} vehicles have not sold <in a month>:\", \"{names}\", \"Note: {note}\"]\n",
    ),
    (
        "parts/price_cut.notification.toml",
        "says = [\"Price: {price}\", \"Was: {was}\", \"Reason: {reason}\"]\n",
        "says = [\"Now {price}\", \"It was {was}, because {reason}\", \"{price}, to the \\\"day\\\"\"]\n",
    ),
];

#[test]
fn a_notifications_declared_words_match_their_golden() -> Result<(), String> {
    let app = support::scratch(
        "words-golden",
        &support::folder("recipes/notification/inbox"),
    )?;
    support::done(&app, AGED)?;
    support::done(&app, CUT)?;
    support::done(&app, WELCOME)?;
    for (path, from, to) in WORDS {
        support::edit(&app, path, from, to)?;
    }
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What a notification's spec is refused for: its text, and what the refusal
/// says.
const REFUSALS: [(&str, &str); 12] = [
    (
        "via = \"mail\"\n[fields]\nday = \"text\"\n[mail]\nsays = [\"By {when}\"]\n",
        "`{when}` names no field of `[fields]`",
    ),
    (
        "via = \"mail\"\n[fields]\nday = \"text\"\n[mail]\nsays = [\"By {day\"]\n",
        "has a `{` or a `}` that names no field",
    ),
    (
        "via = \"mail\"\n[fields]\nnames = \"lines\"\n[mail]\nsays = [\"These: {names}\"]\n",
        "`{names}` is a list, alone on its line",
    ),
    (
        "via = \"app\"\n[fields]\nnote = \"text?\"\n[notice]\ntitle = \"About {note}\"\n",
        "the notice's `title`: `{note}` may have none",
    ),
    (
        "via = \"app\"\n[fields]\nids = \"lines\"\n[notice]\nlink = \"/tasks/{ids}\"\n",
        "the notice's `link`: `{ids}` may have none",
    ),
    (
        "via = \"app\"\n[fields]\n[notice]\nlink = \"tasks\"\n",
        "is a path of the app, from `/`",
    ),
    (
        "via = \"mail\"\n[fields]\nname = \"text\"\n",
        "`name` is not a field's name",
    ),
    (
        "via = \"mail\"\n[fields]\nDay = \"text\"\n",
        "`Day` is not a field's name",
    ),
    (
        "via = \"mail\"\n[fields]\nday = \"date\"\n",
        "`day = \"date\"` is no type",
    ),
    (
        "via = \"mail\"\n[fields]\n[notice]\nsays = []\n",
        "`[notice]` is for a notification `via` app",
    ),
    (
        "via = \"app\"\n[fields]\n[mail]\nsays = []\n",
        "`[mail]` is for a notification `via` mail",
    ),
    (
        "via = \"mail\"\n[mail]\nsays = []\n",
        "`[mail]` and `[notice]` are a notification's words, which need `[fields]`",
    ),
];

#[test]
fn a_notifications_words_that_cannot_be_written_are_refused() -> Result<(), String> {
    let app = support::scratch("words-refused", &golden())?;
    let path = "parts/other.notification.toml";
    for (words, says) in REFUSALS {
        let text = format!("name = \"Other\"\nabout = \"Another notification.\"\n{words}");
        fs::write(app.join(path), text).map_err(|error| format!("cannot write {path}: {error}"))?;
        support::refused(&app, &["regenerate", "--check"], &[says])?;
    }
    fs::remove_file(app.join(path)).map_err(|error| format!("cannot delete {path}: {error}"))?;
    support::refused(
        &app,
        &[
            "make:notification",
            "Other",
            "--about",
            "x",
            "--field",
            "day",
        ],
        &["`--field day` is `<name>:<type>`"],
    )?;
    support::refused(
        &app,
        &[
            "make:notification",
            "Other",
            "--about",
            "x",
            "--field",
            "day:text?",
            "--field",
            "day:text",
        ],
        &["`day` is named twice"],
    )?;
    support::refused(
        &app,
        &[
            "make:notification",
            "Other",
            "--about",
            "x",
            "--field",
            "items:lines?",
        ],
        &["a list says none when it is empty"],
    )?;
    // A notification written by hand is not written over when its spec is
    // given words: its file and its view are the app's.
    let stale = "parts/stale_stock.notification.toml";
    support::edit(
        &app,
        stale,
        "via = \"mail,app\"\n",
        "via = \"mail,app\"\n[fields]\n",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "`src/notifications/stale_stock.rs` is the app's, with no `@generated` line",
            "`resources/views/mail/stale-stock.html` is the app's",
        ],
    )
}
