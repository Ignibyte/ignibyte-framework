//! The `seed` recipe: the rows an app is tried with, as data. Its spec, in
//! `seeds/`, names an entity, the fields that find a row (`by`) and the rows,
//! a `[[row]]` each. From it a seeder of Laravel's is generated, which
//! `db:seed <name>` runs: it finds each row by its `by` fields and makes the
//! ones that are not there, so a second run adds none.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;
use toml::Table;
use toml::Value;

use crate::catalog;
use crate::catalog::Kind;
use crate::clock;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::entity::Drops;
use crate::entity::Example;
use crate::entity::Field;
use crate::entity::Limit;
use crate::entity::Spec;
use crate::entity::Type;
use crate::error::Error;
use crate::module;
use crate::outputs;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::surface::Item;

/// The folder of the specs.
const FOLDER: &str = "seeds";

/// What a spec's file name ends in.
const SUFFIX: &str = ".seed.toml";

/// The names a seed cannot have: the recipe's own file, and Laravel's
/// default seeder, which the app's `database/seeders/mod.rs` holds.
const KEPT: [&str; 2] = ["Mod", "Database"];

/// The model a reference to a member of the staff names.
const USER: &str = "User";

/// What a `use` line of the app's own starts with.
const OWN: &str = "use crate::";

/// The longest a `string` is when its spec says no `max`.
const LONGEST: i64 = 255;

/// What a relative date starts with.
const TODAY: &str = "today";

/// A seed of the app.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seed {
    /// The seed, in Pascal case.
    pub(crate) name: String,
    /// One line saying what its rows are for.
    about: String,
    /// The entity whose rows it makes.
    entity: String,
    /// The fields a row is found by.
    by: Vec<String>,
    /// The email of the user whose rows they are, for an entity with an owner.
    owner: Option<String>,
    /// The rows.
    #[serde(default, rename = "row")]
    rows: Vec<Table>,
}

/// What `ignibyte make:seed` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The seed, in Pascal case.
    pub(crate) name: &'given str,
    /// What its rows are for.
    pub(crate) about: &'given str,
    /// `--entity`.
    pub(crate) entity: &'given str,
    /// Each `--by`.
    pub(crate) by: Vec<String>,
    /// `--owner`.
    pub(crate) owner: Option<&'given str>,
}

/// One row, as the seeder's template is given it.
#[derive(Debug, Serialize)]
struct Line {
    /// What finds it, as Rust: `Model::column.eq(value) & …`.
    condition: String,
    /// Its other values, as the fields of a `create!`: `column: value`.
    values: Vec<String>,
}

/// What the templates are given of one seed.
#[derive(Debug, Serialize)]
struct View {
    /// The name: `Customers`.
    name: String,
    /// The name in snake case, which is its seeder's: `customers`.
    file: String,
    /// What its rows are for.
    about: String,
    /// The spec's path.
    spec: String,
    /// The model.
    model: String,
    /// The fields a row is found by, said.
    by_said: String,
    /// The owner's email, as a Rust literal.
    owner: Option<String>,
    /// The seeders run first, whose rows its rows refer to.
    first: Vec<String>,
    /// The `use` lines of other crates it needs beyond the seeder and
    /// `create!`.
    uses: Vec<String>,
    /// The `use` lines of the app's own it needs.
    own: Vec<String>,
    /// Its rows.
    rows: Vec<Line>,
}

/// What the module that declares every seed is given.
#[derive(Debug, Serialize)]
struct Listing<'views> {
    /// The seeds, in their files' order.
    seeds: &'views [View],
}

/// A value of a row, as Rust.
#[derive(Debug, Default)]
struct Rust {
    /// The expression.
    text: String,
    /// The `use` lines it needs.
    uses: Vec<String>,
    /// The seeder that must run first, for a reference to one of its rows.
    first: Option<String>,
}

impl Rust {
    /// An expression that needs nothing.
    fn bare(text: String) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }

    /// An expression that needs the `use` line `line`.
    fn using(text: String, line: &str) -> Self {
        Self {
            text,
            uses: vec![line.to_owned()],
            first: None,
        }
    }
}

impl Record for Seed {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("seed", &self.name, &self.about);
        if KEPT.contains(&self.name.as_str()) || rules::is_keyword(&rules::snake(&self.name)) {
            out.push(format!(
                "`{}` names a seeder that is not the seed's",
                self.name
            ));
        }
        if self.by.is_empty() {
            out.push(
                "`by` names no field: a seed finds each row by its `by` fields, so a second run \
                 adds none"
                    .to_owned(),
            );
        }
        for (at, name) in self.by.iter().enumerate() {
            if self.by.iter().take(at).any(|other| other == name) {
                out.push(format!("`by` names `{name}` twice"));
            }
        }
        if self.rows.is_empty() {
            out.push("it has no `[[row]]`".to_owned());
        }
        if let Some(owner) = &self.owner
            && !is_email(owner)
        {
            out.push(format!("`owner = \"{owner}\"` is no email"));
        }
        out
    }
}

impl Seed {
    /// Why it cannot be of the entity `spec`, whose spec is at `of`, when the
    /// app's seeds are `seeds`, one line each.
    fn misfit(&self, spec: &Spec, of: &str, seeds: &[(String, Self)]) -> Vec<String> {
        let mut out = Vec::new();
        if module::of(of).is_some() {
            out.push(format!("`{}` is a module's, which has no seed", spec.name));
            return out;
        }
        match (&spec.owner, &self.owner) {
            (Some(owner), None) => out.push(format!(
                "`{}`'s rows are each a user's (`{owner}`): `owner` is the email of the user \
                 whose rows they are",
                spec.name
            )),
            (None, Some(_)) => out.push(format!(
                "`{}` has no `owner`, and its rows are no user's: leave `owner` out",
                spec.name
            )),
            _ => {}
        }
        for name in &self.by {
            let Some(field) = spec.field(name) else {
                out.push(format!(
                    "`by` names `{name}`, which is no field of `{}`",
                    spec.name
                ));
                continue;
            };
            if field.optional || !is_findable(field) {
                out.push(format!(
                    "`by` names `{name}`: a row is found by a required `string`, `text`, number, \
                     `date`, `time`, `enum` or `reference`, and no counter"
                ));
            }
        }
        if !out.is_empty() {
            return out;
        }
        let mut found = BTreeSet::new();
        for (at, row) in self.rows.iter().enumerate() {
            let nth = at + 1;
            let problems = self.unfit(spec, row, seeds);
            out.extend(
                problems
                    .into_iter()
                    .map(|line| format!("row {nth}: {line}")),
            );
            let key: Vec<String> = self
                .by
                .iter()
                .map(|name| row.get(name).map(inline).unwrap_or_default())
                .collect();
            if !found.insert(key) {
                out.push(format!(
                    "row {nth}: an earlier row has the same `by` values, so it would be found \
                     and never made"
                ));
            }
        }
        out
    }

    /// Why `row` cannot be a row of `spec`, one line each.
    fn unfit(&self, spec: &Spec, row: &Table, seeds: &[(String, Self)]) -> Vec<String> {
        let mut out = Vec::new();
        for (name, value) in row {
            let Some(field) = spec.field(name) else {
                out.push(format!("`{name}` is no field of `{}`", spec.name));
                continue;
            };
            if spec.owner.as_deref() == Some(name) {
                out.push(format!(
                    "`{name}` is the owner, whom the seed's `owner` names"
                ));
            } else if let Err(problem) = rust(spec, name, field, value, seeds) {
                out.push(format!("`{name}` {problem}"));
            }
        }
        for name in &self.by {
            if spec.owner.as_deref() != Some(name.as_str()) && !row.contains_key(name) {
                out.push(format!("it gives no `{name}`, which `by` names"));
            }
        }
        for (name, field) in &spec.fields {
            let needed = !field.optional
                && field.default.is_none()
                && field.counter.is_none()
                && !entity::is_files(field.ty)
                && spec.owner.as_deref() != Some(name.as_str());
            if needed && !row.contains_key(name) && field.example.is_none() {
                out.push(format!(
                    "it gives no `{name}`, which is required and has no `example` or `default`"
                ));
            }
        }
        out
    }

    /// The spec's text, as `make:seed` writes it.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\nentity = {}\n{}",
            entity::quote(&self.name),
            entity::quote(&self.about),
            entity::quote(&self.entity),
            entity::array("by", &self.by),
        );
        if let Some(owner) = &self.owner {
            out.push_str(&format!("owner = {}\n", entity::quote(owner)));
        }
        for row in &self.rows {
            out.push_str("\n[[row]]\n");
            for (name, value) in row {
                out.push_str(&format!("{name} = {}\n", inline(value)));
            }
        }
        out
    }

    /// What the templates are given, when its spec is at `path`, its entity
    /// is `spec` and the app's seeds are `seeds`. Its problems are found
    /// before, so a value that does not fit is left out here.
    fn view(&self, path: &str, spec: &Spec, seeds: &[(String, Self)]) -> View {
        let model = spec.name.clone();
        let mut uses = BTreeSet::from([format!("use crate::models::{model};")]);
        let mut first = BTreeSet::new();
        let mut rows = Vec::new();
        for row in &self.rows {
            let mut condition = Vec::new();
            let mut values = Vec::new();
            for (name, field) in &spec.fields {
                let column = if field.ty == Type::Reference {
                    format!("{name}_id")
                } else {
                    name.clone()
                };
                let value = if spec.owner.as_deref() == Some(name.as_str()) {
                    Some(Rust::bare("owner".to_owned()))
                } else {
                    let given = row.get(name).cloned().or_else(|| {
                        (!field.optional)
                            .then(|| field.example.as_ref().map(example))
                            .flatten()
                    });
                    given.and_then(|value| rust(spec, name, field, &value, seeds).ok())
                };
                let Some(value) = value else { continue };
                uses.extend(value.uses);
                first.extend(value.first);
                if self.by.contains(name) {
                    condition.push(format!("{model}::{column}.eq({})", value.text));
                } else {
                    values.push(format!("{column}: {}", value.text));
                }
            }
            rows.push(Line {
                condition: condition.join(" & "),
                values,
            });
        }
        let by: Vec<String> = self.by.iter().map(|name| format!("`{name}`")).collect();
        View {
            name: self.name.clone(),
            file: rules::snake(&self.name),
            about: self.about.clone(),
            spec: path.to_owned(),
            model,
            by_said: by.join(" and "),
            owner: self.owner.as_ref().map(|owner| format!("{owner:?}")),
            first: first.into_iter().collect(),
            uses: uses
                .iter()
                .filter(|line| !line.starts_with(OWN))
                .cloned()
                .collect(),
            own: uses
                .iter()
                .filter(|line| line.starts_with(OWN))
                .cloned()
                .collect(),
            rows,
        }
    }
}

/// The value `value` of `spec`'s field `name` as Rust, wrapped in `Some`
/// when the field may have none.
///
/// # Errors
///
/// Why the value does not fit the field, after its name.
fn rust(
    spec: &Spec,
    name: &str,
    field: &Field,
    value: &Value,
    seeds: &[(String, Seed)],
) -> Result<Rust, String> {
    let mut rust = match field.ty {
        Type::String | Type::Text => text(field, value)?,
        Type::Int | Type::Bigint => Rust::bare(number(field, value)?.to_string()),
        Type::Decimal => Rust::bare(format!("super::decimal({:?})?", decimal(field, value)?)),
        Type::Bool => Rust::bare(
            value
                .as_bool()
                .ok_or("is a `bool`: `true` or `false`")?
                .to_string(),
        ),
        Type::Date => date(value)?,
        Type::Time => time(value)?,
        Type::Datetime => Rust::bare(format!("super::moment({:?})?", moment(value)?)),
        Type::Enum => {
            let word = value.as_str().unwrap_or_default();
            let values = field.values.clone().unwrap_or_default();
            if !values.iter().any(|one| one == word) {
                return Err(format!(
                    "is one of {}",
                    values
                        .iter()
                        .map(|one| format!("`{one}`"))
                        .collect::<Vec<String>>()
                        .join(", ")
                ));
            }
            let ty = entity::enum_name(spec, name);
            Rust::using(
                format!("{ty}::{}", rules::pascal(word)),
                &format!("use crate::models::{ty};"),
            )
        }
        Type::Reference => referred(spec, field, value, seeds)?,
        Type::Json => {
            let json = serde_json::to_string(value).map_err(|error| error.to_string())?;
            Rust::bare(format!("serde_json::json!({json})"))
        }
        Type::File | Type::Files => {
            return Err("keeps files, and a seeded row starts with none".to_owned());
        }
    };
    if field.counter.is_some() {
        return Err("is a counter, which the database gives".to_owned());
    }
    if field.optional {
        rust.text = format!("Some({})", rust.text);
    }
    Ok(rust)
}

/// A reference's value: a row of the target's own seed by its one `by`
/// field, or a user by email.
///
/// # Errors
///
/// Why the value names no row a seed makes.
fn referred(
    spec: &Spec,
    field: &Field,
    value: &Value,
    seeds: &[(String, Seed)],
) -> Result<Rust, String> {
    let to = field.to.clone().unwrap_or_default();
    let Some(key) = value.as_str() else {
        return Err(format!("names a row of `{to}` by text"));
    };
    if to == USER {
        if !is_email(key) {
            return Err("names a user by their email".to_owned());
        }
        return Ok(Rust::bare(format!("super::user({key:?}).await?")));
    }
    if to == spec.name {
        return Err(format!(
            "names a row of `{to}`, whose rows this seed makes: a seed's rows refer to \
             another seed's"
        ));
    }
    let Some((_, seed)) = seeds.iter().find(|(_, seed)| seed.entity == to) else {
        return Err(format!(
            "names a row of `{to}`, which no seed makes: make one with `make:seed`"
        ));
    };
    let [by] = seed.by.as_slice() else {
        return Err(format!(
            "names a row of `{to}`, whose seed `{}` finds a row by more than one field",
            seed.name
        ));
    };
    let made = seed
        .rows
        .iter()
        .any(|row| row.get(by).and_then(Value::as_str) == Some(key));
    if !made {
        return Err(format!(
            "names `{key}`, which is the `{by}` of no row of the seed `{}`",
            seed.name
        ));
    }
    Ok(Rust {
        text: format!("{to}::query().filter({to}::{by}.eq({key:?})).first_or_fail().await?.id"),
        uses: vec![format!("use crate::models::{to};")],
        first: Some(rules::snake(&seed.name)),
    })
}

/// Whether a row can be found by `field`.
fn is_findable(field: &Field) -> bool {
    field.counter.is_none()
        && matches!(
            field.ty,
            Type::String
                | Type::Text
                | Type::Int
                | Type::Bigint
                | Type::Date
                | Type::Time
                | Type::Enum
                | Type::Reference
        )
}

/// Whether `text` reads as an email address.
fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && domain.contains('.') && !text.contains(char::is_whitespace)
    })
}

/// `value` as TOML writes it on one line.
pub(crate) fn inline(value: &Value) -> String {
    match value {
        Value::String(text) => entity::quote(text),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Boolean(flag) => flag.to_string(),
        Value::Datetime(moment) => moment.to_string(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(inline).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Table(table) if table.is_empty() => "{}".to_owned(),
        Value::Table(table) => {
            let pairs: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{} = {}", entity::quote(key), inline(value)))
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
    }
}

/// A field's `example` as a value of a row.
fn example(example: &Example) -> Value {
    match example {
        Example::Text(text) => Value::String(text.clone()),
        Example::Number(number) => Value::Integer(*number),
        Example::Flag(flag) => Value::Boolean(*flag),
    }
}

/// A text's value.
///
/// # Errors
///
/// Why it does not fit `field`.
fn text(field: &Field, value: &Value) -> Result<Rust, String> {
    let text = value.as_str().ok_or("is text")?;
    let longest = match (&field.max, field.ty) {
        (Some(Limit::Number(most)), _) => Some(*most),
        (None, Type::String) => Some(LONGEST),
        _ => None,
    };
    let length = i64::try_from(text.chars().count()).unwrap_or(i64::MAX);
    if let Some(longest) = longest
        && length > longest
    {
        return Err(format!("is longer than its {longest} characters"));
    }
    if field.lower && text.chars().any(char::is_uppercase) {
        return Err("is kept in lower case".to_owned());
    }
    if field.email && !is_email(text) {
        return Err("is an email address".to_owned());
    }
    Ok(Rust::bare(format!("{text:?}")))
}

/// A whole number's value.
///
/// # Errors
///
/// Why it does not fit `field`.
fn number(field: &Field, value: &Value) -> Result<i64, String> {
    let number = value.as_integer().ok_or("is a whole number")?;
    if field.ty == Type::Int && i32::try_from(number).is_err() {
        return Err("is too large for an `int`".to_owned());
    }
    if let Some(Limit::Number(least)) = &field.min
        && number < *least
    {
        return Err(format!("is less than its `min`, {least}"));
    }
    if let Some(Limit::Number(most)) = &field.max
        && number > *most
    {
        return Err(format!("is more than its `max`, {most}"));
    }
    Ok(number)
}

/// A decimal's value, as its text.
///
/// # Errors
///
/// Why it does not fit `field`.
fn decimal(field: &Field, value: &Value) -> Result<String, String> {
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Integer(number) => number.to_string(),
        _ => return Err("is a decimal, as text: `\"18.50\"`".to_owned()),
    };
    let digits = text.strip_prefix('-').unwrap_or(&text);
    let (whole, after) = digits.split_once('.').unwrap_or((digits, ""));
    let read = !whole.is_empty()
        && whole.chars().all(|c| c.is_ascii_digit())
        && after.chars().all(|c| c.is_ascii_digit());
    if !read {
        return Err(format!("is a decimal, as text: `\"18.50\"`, not `{text}`"));
    }
    let scale = field.scale.unwrap_or_default();
    if u32::try_from(after.len()).unwrap_or(u32::MAX) > scale {
        return Err(format!("has more than its {scale} digits after the point"));
    }
    let precision = field.precision.unwrap_or(u32::MAX);
    let length = u32::try_from(whole.len() + after.len()).unwrap_or(u32::MAX);
    if length > precision {
        return Err(format!("has more than its {precision} digits"));
    }
    if let Some(Limit::Number(least)) = &field.min
        && text.starts_with('-')
        && *least >= 0
    {
        return Err(format!("is less than its `min`, {least}"));
    }
    Ok(text)
}

/// The year, month and day `text` says, `YYYY-MM-DD`.
fn day(text: &str) -> Option<(i32, u8, u8)> {
    let mut parts = text.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let year: i32 = year.parse().ok()?;
    let month: u8 = month.parse().ok()?;
    let day: u8 = day.parse().ok()?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    (1..=last).contains(&day).then_some((year, month, day))
}

/// A date's value: `YYYY-MM-DD`, `today`, or `today-<n>` and `today+<n>`
/// days.
///
/// # Errors
///
/// Why it does not read.
fn date(value: &Value) -> Result<Rust, String> {
    const WRONG: &str = "is a date: `YYYY-MM-DD`, `today`, or `today-<n>` or `today+<n>` days";
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Datetime(moment) if moment.time.is_none() => moment.to_string(),
        _ => return Err(WRONG.to_owned()),
    };
    if let Some(rest) = text.strip_prefix(TODAY) {
        let today = "use laravel::time::today;";
        if rest.is_empty() {
            return Ok(Rust::using("today()".to_owned(), today));
        }
        let (sign, days) = rest.split_at_checked(1).ok_or(WRONG)?;
        let days: u32 = days.parse().map_err(|_| WRONG.to_owned())?;
        let verb = match sign {
            "-" => "minus",
            "+" => "plus",
            _ => return Err(WRONG.to_owned()),
        };
        return Ok(Rust {
            text: format!("today().{verb}({days}.days())"),
            uses: vec![
                today.to_owned(),
                "use laravel::time::Dates;".to_owned(),
                "use laravel::time::ToSpan;".to_owned(),
            ],
            first: None,
        });
    }
    let (year, month, day) = day(&text).ok_or(WRONG)?;
    Ok(Rust::using(
        format!("civil::date({year}, {month}, {day})"),
        "use laravel::time::civil;",
    ))
}

/// A time of day's value: `HH:MM`, as text.
///
/// # Errors
///
/// Why it does not read.
fn time(value: &Value) -> Result<Rust, String> {
    let wrong = |such: &str| format!("is a time of day, `HH:MM` as text: `\"{such}\"`");
    let text = match value {
        Value::String(text) => text,
        // TOML has a time of its own, which it writes with seconds.
        Value::Datetime(bare) if bare.date.is_none() => {
            return Err(wrong(clock::said(&bare.to_string())));
        }
        _ => return Err(wrong("09:30")),
    };
    let (hour, minute) = clock::read(text).ok_or_else(|| wrong("09:30"))?;
    Ok(Rust::using(
        format!("civil::time({hour}, {minute}, 0, 0)"),
        "use laravel::time::civil;",
    ))
}

/// A moment's value, as its text: `YYYY-MM-DDTHH:MM:SSZ`, in UTC.
///
/// # Errors
///
/// Why it does not read.
fn moment(value: &Value) -> Result<String, String> {
    const WRONG: &str = "is a moment in UTC: `YYYY-MM-DDTHH:MM:SSZ`";
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Datetime(moment) => moment.to_string(),
        _ => return Err(WRONG.to_owned()),
    };
    let (date, time) = text.split_once('T').ok_or(WRONG)?;
    let time = time.strip_suffix('Z').ok_or(WRONG)?;
    let parts: Vec<&str> = time.split(':').collect();
    let fits = |part: &str, most: u8| {
        part.len() == 2 && part.parse::<u8>().is_ok_and(|number| number <= most)
    };
    let clock = matches!(parts.as_slice(), [hour, minute, second]
        if fits(hour, 23) && fits(minute, 59) && fits(second, 59));
    if day(date).is_none() || !clock {
        return Err(WRONG.to_owned());
    }
    Ok(text)
}

/// The value `make:seed` writes for `spec`'s field `name` in its one row:
/// the field's example, or one of its type; none for one the row needs not
/// give.
fn written(
    spec: &Spec,
    name: &str,
    field: &Field,
    by: &[String],
    seeds: &[(String, Seed)],
) -> Option<Value> {
    let found = by.iter().any(|one| one == name);
    let needed = found || (!field.optional && field.default.is_none());
    if !needed
        || field.counter.is_some()
        || entity::is_files(field.ty)
        || spec.owner.as_deref() == Some(name)
        || (!found && field.example.is_some())
    {
        return None;
    }
    if let Some(given) = &field.example {
        return Some(example(given));
    }
    let least = match &field.min {
        Some(Limit::Number(least)) => *least,
        _ => 1,
    };
    Some(match field.ty {
        Type::Int | Type::Bigint => Value::Integer(least),
        Type::Decimal => Value::String(least.to_string()),
        Type::Bool => Value::Boolean(false),
        Type::Date => Value::String(TODAY.to_owned()),
        Type::Time => Value::String("09:00".to_owned()),
        Type::Datetime => Value::String("2026-01-01T09:00:00Z".to_owned()),
        Type::Enum => Value::String(
            field
                .values
                .as_ref()
                .and_then(|values| values.first().cloned())
                .unwrap_or_default(),
        ),
        Type::Reference => {
            let to = field.to.clone().unwrap_or_default();
            let key = seeds
                .iter()
                .find(|(_, seed)| seed.entity == to)
                .and_then(|(_, seed)| {
                    let by = seed.by.first()?;
                    seed.rows.first()?.get(by).cloned()
                });
            key.unwrap_or_else(|| Value::String("someone@example.test".to_owned()))
        }
        Type::Json => Value::Table(Table::new()),
        Type::String | Type::Text | Type::File | Type::Files => {
            Value::String(format!("{} 1", rules::pascal(name)))
        }
    })
}

/// The app's seeds, each with its spec's path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn all(root: &Path) -> Result<Vec<(String, Seed)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// The entity each of `seeds` makes rows of, with its spec's path.
///
/// # Errors
///
/// [`Error::Specs`] naming each seed whose entity there is not, or whose rows
/// do not fit it, and what [`entity::specs`] returns.
fn entities<'seeds>(
    root: &Path,
    seeds: &'seeds [(String, Seed)],
) -> Result<Vec<(&'seeds str, &'seeds Seed, Spec)>, Error> {
    let specs = entity::specs(root)?;
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for (path, seed) in seeds {
        let Some((of, spec)) = specs.iter().find(|(_, spec)| spec.name == seed.entity) else {
            problems.push(format!(
                "{path}: `entity` is `{}`, and the app has no such entity",
                seed.entity
            ));
            continue;
        };
        let found = seed.misfit(spec, of, seeds);
        problems.extend(found.into_iter().map(|line| format!("{path}: {line}")));
        out.push((path.as_str(), seed, spec.clone()));
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

/// `ignibyte make:seed`: the seed `given` describes, with one row of the
/// fields' examples.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused; [`Error::Drift`] when the app is
/// behind its specs already; and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("seed")?;
    let file = rules::snake(given.name);
    let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
    entity::regenerate(root, Drops::Refused, None, Mode::Check)?;
    let mut seeds = all(root)?;
    let specs = entity::specs(root)?;
    let Some((_, spec)) = specs.iter().find(|(_, spec)| spec.name == given.entity) else {
        return Err(Error::Specs(vec![format!(
            "`--entity {}` is no entity of the app's",
            given.entity
        )]));
    };
    let mut row = Table::new();
    for (name, field) in &spec.fields {
        if let Some(value) = written(spec, name, field, &given.by, &seeds) {
            row.insert(name.clone(), value);
        }
    }
    let seed = Seed {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        entity: given.entity.to_owned(),
        by: given.by,
        owner: given.owner.map(str::to_owned),
        rows: vec![row],
    };
    let problems = seed.problems();
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    seeds.push((path.clone(), seed));
    seeds.sort_by(|(left, _), (right, _)| left.cmp(right));
    let planned = plan(root, &seeds)?;
    let seams: Vec<Planned> = planned
        .iter()
        .filter(|one| one.kind == Kind::Seam && one.path == path)
        .cloned()
        .collect();
    record::absent(root, &format!("make:seed {}", given.name), &seams)?;
    engine::apply(root, &planned, mode)
}

/// What `regenerate` writes for the app's seeds: nothing in an app that never
/// had one.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let seeds = all(root)?;
    let planned = plan(root, &seeds)?;
    let mut had = !seeds.is_empty();
    for one in &planned {
        had = had || engine::holds(root, one)?;
    }
    if had { Ok(planned) } else { Ok(Vec::new()) }
}

/// The app's seeds as the surface names them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, seed)| {
            let item = Item {
                name: seed.name,
                about: Some(seed.about),
                path,
                ..Item::default()
            };
            ("seed", item)
        })
        .collect())
}

/// Everything the recipe writes for `seeds`.
fn plan(root: &Path, seeds: &[(String, Seed)]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("seed")?;
    let given = entities(root, seeds)?;
    let views: Vec<View> = given
        .iter()
        .map(|(path, seed, spec)| seed.view(path, spec, seeds))
        .collect();
    let mut out = Vec::new();
    for output in &recipe.outputs {
        match output.kind {
            Kind::Seam => out.extend(seeds.iter().map(|(path, seed)| Planned {
                path: path.clone(),
                kind: output.kind,
                recipe: recipe.id.clone(),
                text: seed.text(),
                region: None,
                anchor: None,
            })),
            Kind::Wire => out.push(outputs::planned(&recipe, output)?),
            Kind::Generated | Kind::Region | Kind::Once => {
                if output.path.contains("{{") {
                    for view in &views {
                        let names = [("file", view.file.as_str())];
                        out.push(outputs::rendered(&recipe, output, &names, view)?);
                    }
                } else {
                    let listing = Listing { seeds: &views };
                    out.push(outputs::rendered(&recipe, output, &[], &listing)?);
                }
            }
        }
    }
    Ok(out)
}
