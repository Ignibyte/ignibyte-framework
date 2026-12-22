//! What a field's spec says of its values: the golden of an entity with every
//! rule, a check of the app's and a counter, and what is refused.

use std::path::PathBuf;

use crate::support;

/// The golden: the seed with the shell, a check, an entity with every rule
/// and its crud, a counter it gains later, and a form with rules.
fn golden() -> PathBuf {
    support::folder("recipes/check/golden")
}

/// The check a field names.
const CHECK: &[&str] = &[
    "make:check",
    "CheckDigit",
    "--about",
    "The last character is the sum of the others.",
];

/// The check a time names.
const HOURS: &[&str] = &[
    "make:check",
    "OfficeHours",
    "--about",
    "The desk is open from 09:00 to 18:00.",
    "--of",
    "time",
];

/// An entity with a field of each rule the command line takes.
const CRATE: &[&str] = &[
    "make:entity",
    "Parcel",
    "--field",
    "number:string:40:counter(P-,5)",
    "--field",
    "barcode:string:17:check(CheckDigit):label(Barcode (EAN))",
    "--field",
    "handover:enum:door,desk=desk",
    "--field",
    "email:string:120:lower:email:optional:required_if(handover,door)",
    "--field",
    "collect_at:time:optional:required_if(handover,desk):check(OfficeHours):label(Collected (09:00 to 18:00))",
    "--field",
    "ready_by:time=09:00",
    "--field",
    "year:int:min(1900):max(this_year+1)",
    "--field",
    "weight:decimal:6,2:min(0.01):max(1000):unit(kg)",
    "--field",
    "insured:decimal:8,2:optional:currency(USD)",
    "--field",
    "state:enum:waiting,sent:app=waiting",
    "--field",
    "sent_at:datetime:app:optional",
    "--read",
    "user",
    "--write",
    "user",
    "--delete",
    "user",
    "--at",
    "2026_12_15_100000",
];

/// A form with rules of its own.
const FORM: &[&str] = &[
    "make:form",
    "Booking",
    "--field",
    "barcode:string:17:check(CheckDigit)",
    "--field",
    "year:int:min(this_year)",
    "--field",
    "arrives:time:check(OfficeHours)",
];

/// A list narrowed by a range of a time, and ordered by it.
const LIST: &[&str] = &[
    "make:list",
    "Collections",
    "--entity",
    "Parcel",
    "--column",
    "barcode",
    "--column",
    "collect_at",
    "--filter",
    "collect_at",
    "--sort",
    "collect_at",
];

/// The spec of the entity.
const SPEC: &str = "entities/parcel.entity.toml";

#[test]
fn a_field_with_every_rule_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("rule-golden", &support::seed())?;
    for command in [
        &["make:shell"],
        CHECK,
        HOURS,
        CRATE,
        &["make:crud", "Parcel"],
        FORM,
        LIST,
    ] {
        support::done(&app, command)?;
    }
    support::edit(
        &app,
        SPEC,
        "barcode = { type = \"string\", max = 17,",
        "barcode = { type = \"string\", max = 17, pattern = \"[A-Z0-9]+\",",
    )?;
    support::edit(
        &app,
        SPEC,
        "values = [\"waiting\", \"sent\"]",
        "labels = { waiting = \"Not sent yet\" }, values = [\"waiting\", \"sent\"]",
    )?;
    support::edit(
        &app,
        SPEC,
        "sent_at = {",
        "ticket = { type = \"bigint\", counter = { from = 1000, by = \"created_at\" } }\nsent_at = {",
    )?;
    support::done(&app, &["regenerate", "--at", "2026_12_15_100100"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_rule_alone_writes_no_migration() -> Result<(), String> {
    let app = support::scratch("rule-no-migration", &golden())?;
    support::edit(&app, SPEC, "min = 1900", "min = 1950")?;
    let run = support::done(&app, &["regenerate", "--dry-run"])?;
    if run.stdout.contains("src/migrations") {
        return Err(format!(
            "a changed `min` wrote a migration, and no column holds one:\n{}",
            run.stdout
        ));
    }
    Ok(())
}

#[test]
fn a_rule_that_does_not_fit_its_field_is_refused() -> Result<(), String> {
    let app = support::scratch("rule-refused", &golden())?;
    let cases: [(&str, &str); 21] = [
        ("a:string:min(3)", "`min = 3` is no limit of one"),
        ("a:int:max(next_year)", "is no limit of one"),
        ("a:decimal:6,2:min(this_year)", "is no limit of one"),
        ("a:int:min(5):max(4)", "has a `min` above its `max`"),
        ("a:int:lower", "`lower` belongs to a string or a text"),
        (
            "a:bool:check(CheckDigit)",
            "`check` belongs to a string, a text, a date or a time",
        ),
        (
            "a:string:check(Missing)",
            "`ignibyte make:check Missing --about …` makes it",
        ),
        (
            "a:int:app",
            "is set by the app, and a form makes the row without it",
        ),
        ("a:int:min(1):app=1", "its rules are a form's"),
        (
            "a:bool:counter",
            "a `counter` numbers an int, a bigint or a string",
        ),
        (
            "a:int:counter(P-,5)",
            "has a `counter` with a `prefix` or `digits`",
        ),
        (
            "a:string:20:counter(P-,5)",
            "its `counter` may grow to 21 characters",
        ),
        ("a:int:counter:optional", "which gives every row a value"),
        ("a:text:email", "`email` belongs to a string"),
        ("a:string:search", "`choices` belongs to a reference"),
        ("a:string:5:email", "no address is shorter than `a@b.co`"),
        (
            "a:string:required_if(b,x)",
            "has a `required_if` and is always required",
        ),
        (
            "a:bool:optional:required_if(b,x)",
            "for a field that can be empty in a form",
        ),
        (
            "a:string:optional:required_if(gone,x)",
            "by `gone`, which is no `enum` the same form posts",
        ),
        (
            "a:string:optional:required_if(b)",
            "by `b` with no value in `is`",
        ),
        (
            "a:string:optional:required_if(b,z)",
            "by `b = z`, which is none of its `values`",
        ),
    ];
    for (field, wanted) in cases {
        // A check is looked for when a form or a crud is made with it.
        let command: &[&str] = if field.contains("Missing") {
            &["make:form", "Wrong", "--field", field]
        } else {
            &[
                "make:entity",
                "Wrong",
                "--field",
                field,
                "--field",
                "b:enum:x,y",
            ]
        };
        support::refused(&app, command, &[wanted])?;
    }
    // Who may write a row must see both fields to mend what is refused.
    let unseen = [
        "make:entity",
        "Wrong",
        "--field",
        "b:enum:x,y",
        "--field",
        "a:string:optional:read(admin):required_if(b,x)",
        "--read",
        "user",
        "--write",
        "user",
        "--delete",
        "user",
    ];
    support::refused(&app, &unseen, &["not all who may write a row see both"])?;
    support::refused(
        &app,
        &["make:form", "Wrong", "--field", "a:int:counter"],
        &["a form has the fields it posts alone"],
    )
}

#[test]
fn a_field_is_called_and_shown_only_as_it_can_be() -> Result<(), String> {
    let app = support::scratch("rule-shown", &golden())?;
    for (field, wanted) in [
        (
            "a:string:label(It's)",
            "has the `label` `It's`, which is not letters",
        ),
        (
            "a:string:unit(kg)",
            "`unit` belongs to an int, a bigint or a decimal",
        ),
        (
            "a:bool:currency(USD)",
            "`currency` belongs to an int, a bigint or a decimal",
        ),
        ("a:int:currency(usd)", "which is no code of three capitals"),
        (
            "a:int:currency(USD):unit(kg)",
            "has a `currency` and a `unit`",
        ),
    ] {
        support::refused(&app, &["make:entity", "Wrong", "--field", field], &[wanted])?;
    }
    for (from, to, wanted) in [
        (
            "{ waiting =",
            "{ gone =",
            "has a label for `gone`, which is none of its `values`",
        ),
        (
            "year = {",
            "year = { labels = { a = \"A\" },",
            "`labels` belongs to an enum",
        ),
    ] {
        support::edit(&app, SPEC, from, to)?;
        support::refused(&app, &["regenerate"], &[wanted])?;
        support::edit(&app, SPEC, to, from)?;
    }
    Ok(())
}

#[test]
fn a_counter_is_not_given_to_a_column_that_is_there() -> Result<(), String> {
    let app = support::scratch("rule-counter", &golden())?;
    support::edit(&app, SPEC, "prefix = \"P-\"", "prefix = \"Q-\"")?;
    support::refused(
        &app,
        &["regenerate"],
        &["gains, loses or changes its `counter`"],
    )
}

#[test]
fn a_date_names_a_check_of_a_date_and_a_label_holds_a_colon() -> Result<(), String> {
    let app = support::scratch("rule-date-check", &support::folder("recipes/page/golden"))?;
    let about = "Not on a Sunday.";
    support::refused(
        &app,
        &["make:check", "Weekday", "--of", "hours", "--about", about],
        &["`of = \"hours\"` is no kind of check"],
    )?;
    support::done(
        &app,
        &["make:check", "Weekday", "--of", "date", "--about", about],
    )?;
    let check = std::fs::read_to_string(app.join("src/checks/weekday.rs"))
        .map_err(|error| format!("src/checks/weekday.rs: {error}"))?;
    if !check.contains("pub fn check(date: Date) -> Result<(), String>") {
        return Err(format!(
            "the check of a date does not take a `Date`:\n{check}"
        ));
    }
    support::refused(
        &app,
        &[
            "make:form",
            "Visit",
            "--field",
            "note:string:check(Weekday)",
        ],
        &["field `note` is a string, and names the check `Weekday`, which is of a date"],
    )?;
    let label = "opens:string:label(Time, 09:00 to 18:00)";
    support::done(
        &app,
        &[
            "make:entity",
            "Visit",
            "--field",
            "on:date:check(Weekday)",
            "--field",
            label,
        ],
    )?;
    let spec = std::fs::read_to_string(app.join("entities/visit.entity.toml"))
        .map_err(|error| format!("entities/visit.entity.toml: {error}"))?;
    for wanted in ["check = \"Weekday\"", "label = \"Time, 09:00 to 18:00\""] {
        if !spec.contains(wanted) {
            return Err(format!("the spec has no `{wanted}`:\n{spec}"));
        }
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}
