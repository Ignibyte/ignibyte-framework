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

/// An entity with a field of each rule the command line takes.
const CRATE: &[&str] = &[
    "make:entity",
    "Parcel",
    "--field",
    "number:string:40:counter(P-,5)",
    "--field",
    "barcode:string:17:check(CheckDigit):label(Barcode (EAN))",
    "--field",
    "email:string:120:lower:optional",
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
];

/// The spec of the entity.
const SPEC: &str = "entities/parcel.entity.toml";

#[test]
fn a_field_with_every_rule_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("rule-golden", &support::seed())?;
    for command in [
        &["make:shell"],
        CHECK,
        CRATE,
        &["make:crud", "Parcel"],
        FORM,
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
    let cases: [(&str, &str); 13] = [
        ("a:string:min(3)", "`min = 3` is no limit of one"),
        ("a:int:max(next_year)", "is no limit of one"),
        ("a:decimal:6,2:min(this_year)", "is no limit of one"),
        ("a:int:min(5):max(4)", "has a `min` above its `max`"),
        ("a:int:lower", "`lower` belongs to a string or a text"),
        (
            "a:date:check(CheckDigit)",
            "`check` belongs to a string or a text",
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
    ];
    for (field, wanted) in cases {
        // A check is looked for when a form or a crud is made with it.
        let command: &[&str] = if field.contains("Missing") {
            &["make:form", "Wrong", "--field", field]
        } else {
            &["make:entity", "Wrong", "--field", field]
        };
        support::refused(&app, command, &[wanted])?;
    }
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
