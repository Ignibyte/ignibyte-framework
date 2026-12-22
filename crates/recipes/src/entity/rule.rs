//! What a field's spec says of its values beside their type: the rules a
//! form holds a post to, who sets the field, and the counter that numbers
//! it. Each is refused here when it does not fit the field, and said in the
//! words of Laravel's own validation rules.

use std::fmt;

use serde::Deserialize;
use serde::Serialize;

use crate::entity::file;
use crate::entity::spec;
use crate::entity::spec::Field;
use crate::entity::spec::Spec;
use crate::entity::spec::Type;
use crate::role::Access;

/// What a limit that moves with the calendar starts with.
const THIS_YEAR: &str = "this_year";

/// An address, as short as one is: what the audit types in a field for one.
pub(crate) const ADDRESS: &str = "a@b.co";

/// The most digits a counter's number is drawn with: a `bigint`'s.
const MOST_DIGITS: u32 = 19;

/// The end of a `min` or a `max`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(
    untagged,
    expecting = "`min` and `max` are a whole number, or a text: `\"0.50\"` for a decimal, \
                 `\"this_year+1\"` for an int"
)]
pub(crate) enum Limit {
    /// A whole number.
    Number(i64),
    /// A decimal's digits, or the year with a number added.
    Text(String),
}

/// Who gives a field its value.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Setter {
    /// The app's own code: no form has the field.
    App,
}

/// How a reference's control offers the rows it may name, when not all at once.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Offer {
    /// Those whose name holds what is typed, asked for as one types.
    Search,
}

/// The numbers the database gives a field, each once.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Counter {
    /// The first number.
    #[serde(default = "first")]
    pub(crate) from: i64,
    /// What a `string` has before the number: `L-`.
    pub(crate) prefix: Option<String>,
    /// The digits a `string` shows at least, with zeros before the number.
    pub(crate) digits: Option<u32>,
    /// The field whose order the rows there are when it is added are numbered
    /// in; the order they were made in when left out.
    pub(crate) by: Option<String>,
}

/// When a field that may be left out is needed: while another of the same
/// form has one of some values.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct When {
    /// The other field, an `enum`.
    pub(crate) field: String,
    /// The values of it that need this one.
    pub(crate) is: Vec<String>,
}

/// What the rules of a form's fields need beside Laravel's own, which the
/// templates write or import.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Needs {
    /// The app's checks.
    checks: bool,
    /// The rule that moves with the year.
    year: bool,
}

impl Needs {
    /// Those of `fields`.
    pub(crate) fn of(fields: &[(String, Field)]) -> Self {
        Self {
            checks: fields.iter().any(|(_, field)| field.check.is_some()),
            year: fields.iter().any(|(_, field)| field.is_by_year()),
        }
    }
}

/// The number a counter starts at when its spec does not say.
const fn first() -> i64 {
    1
}

/// It as a spec has it.
impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(f, "{number}"),
            Self::Text(text) => f.write_str(&spec::quote(text)),
        }
    }
}

impl Limit {
    /// The limit a `--field` line gives: a whole number, or a text.
    fn read(text: &str) -> Self {
        text.parse()
            .map_or_else(|_| Self::Text(text.to_owned()), Self::Number)
    }

    /// What is added to the year, for a limit that moves with it.
    fn years(&self) -> Option<i64> {
        let Self::Text(text) = self else { return None };
        match text.strip_prefix(THIS_YEAR)? {
            "" => Some(0),
            added => added.parse().ok(),
        }
    }

    /// Whether a field of type `ty` can be held to it.
    fn fits(&self, ty: Type) -> bool {
        match (self, ty) {
            (Self::Number(number), Type::Int) => i32::try_from(*number).is_ok(),
            (Self::Number(_), Type::Bigint | Type::Decimal) => true,
            (Self::Text(_), Type::Int) => self.years().is_some(),
            (Self::Text(text), Type::Decimal) => is_decimal(text),
            _ => false,
        }
    }
    /// The Laravel rule that holds a value to it at `end`. One that moves with
    /// the year is an expression, made as each post is read.
    fn rule(&self, end: End) -> String {
        let name = match end {
            End::Least => "min_value",
            End::Most => "max_value",
        };
        if let Some(added) = self.years() {
            return format!("Rule::{name}(this_year({added}))");
        }
        match self {
            Self::Number(number) => format!("{name}({number})"),
            Self::Text(digits) => format!("{name}({digits})"),
        }
    }

    /// Its value, for the order of two; none for one that moves.
    fn value(&self) -> Option<f64> {
        match self {
            Self::Number(number) => number.to_string().parse().ok(),
            Self::Text(digits) => digits.parse().ok(),
        }
    }
}

/// Which end of a range a limit is.
#[derive(Clone, Copy, Debug)]
enum End {
    /// The least a value may be.
    Least,
    /// The most.
    Most,
}

/// Whether `text` is a number in digits, as `-0.50`.
fn is_decimal(text: &str) -> bool {
    let text = text.strip_prefix('-').unwrap_or(text);
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    match text.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(text),
    }
}

impl When {
    /// The condition a `--field` line gives as `<field>,<value>,<value>`.
    fn read(text: &str) -> Self {
        let mut words = text.split(',').map(str::to_owned);
        Self {
            field: words.next().unwrap_or_default(),
            is: words.collect(),
        }
    }

    /// The Laravel rule that holds a post to it.
    fn rule(&self) -> String {
        let values: Vec<String> = self.is.iter().map(|value| spec::quote(value)).collect();
        match values.as_slice() {
            [value] => format!("required_if({}, {value})", self.field),
            values => format!("required_if({}, [{}])", self.field, values.join(", ")),
        }
    }

    /// What a form of the fields of `spec` says of it: `Needed when Status is
    /// Blocked or Paused.`
    pub(crate) fn said(&self, spec: &Spec) -> String {
        let other = spec.field(&self.field);
        let values: Vec<String> = self
            .is
            .iter()
            .map(|value| other.map_or_else(|| value.clone(), |field| field.value_label(value)))
            .collect();
        let called = other.map_or_else(|| self.field.clone(), |field| field.called(&self.field));
        format!("Needed when {called} is {}.", values.join(" or "))
    }

    /// Why the field `field` of `spec` cannot be needed so, each to follow
    /// ``field `<name>` ``.
    pub(crate) fn problems(&self, spec: &Spec, field: &Field) -> Vec<String> {
        let mut out = Vec::new();
        let name = &self.field;
        if matches!(field.ty, Type::Bool | Type::Json) {
            out.push(format!(
                "is a {}, and `required_if` is for a field that can be empty in a form",
                field.ty.name()
            ));
        } else if !field.optional {
            out.push(
                "has a `required_if` and is always required: give it `optional = true`".to_owned(),
            );
        }
        let other = spec
            .field(name)
            .filter(|other| other.ty == Type::Enum && other.is_posted());
        let Some(other) = other else {
            out.push(format!(
                "has a `required_if` by `{name}`, which is no `enum` the same form posts"
            ));
            return out;
        };
        if self.is.is_empty() {
            out.push(format!(
                "has a `required_if` by `{name}` with no value in `is`"
            ));
        }
        let values = other.values.as_deref().unwrap_or_default();
        let unknown = self.is.iter().filter(|value| !values.contains(value));
        out.extend(unknown.map(|value| {
            format!("has a `required_if` by `{name} = {value}`, which is none of its `values`")
        }));
        if spec.is_written_unseen(field) || spec.is_written_unseen(other) {
            out.push(format!(
                "has a `required_if` by `{name}`, and not all who may write a row see both: they \
                 could not mend what is refused"
            ));
        }
        out
    }

    /// Its text in a spec, with its values as `lay` writes an array.
    pub(crate) fn text(&self, lay: fn(&[String]) -> String) -> String {
        format!(
            "{{ field = {}, is = {} }}",
            spec::quote(&self.field),
            lay(&self.is)
        )
    }
}

impl Counter {
    /// The counter a `--field` line gives as `<from>` or `<prefix>,<digits>`.
    fn read(text: &str) -> Result<Self, String> {
        let number = |text: &str| {
            text.parse::<u32>()
                .map_err(|_| format!("`{text}` is not a whole number"))
        };
        let plain = Self {
            from: first(),
            prefix: None,
            digits: None,
            by: None,
        };
        Ok(match text.split_once(',') {
            Some((prefix, digits)) => Self {
                prefix: Some(prefix.to_owned()),
                digits: Some(number(digits)?),
                ..plain
            },
            None => Self {
                from: number(text)?.into(),
                ..plain
            },
        })
    }

    /// The SQL of what the field holds for the number the SQL `number` gives.
    pub(crate) fn shown(&self, ty: Type, number: &str) -> String {
        if ty != Type::String {
            return number.to_owned();
        }
        let prefix = self.prefix.as_deref().unwrap_or_default();
        match self.digits {
            // Zeros are put before the number, and all but the ones that fill
            // it up are taken away again: `lpad` would cut a longer number.
            Some(digits) if digits > 1 => format!(
                "'{prefix}' || regexp_replace('{}' || ({number})::text, '^0*(?=[0-9]{{{digits}}})', '')",
                "0".repeat(usize::try_from(digits - 1).unwrap_or_default())
            ),
            _ => format!("'{prefix}' || ({number})::text"),
        }
    }

    /// The name of the database's sequence for the column `column` of `table`.
    pub(crate) fn sequence(table: &str, column: &str) -> String {
        format!("{table}_{column}_counter")
    }

    /// Why it cannot number the field `field`, each to follow
    /// ``field `<name>` ``.
    fn problems(&self, field: &Field) -> Vec<String> {
        let mut out = Vec::new();
        if !matches!(field.ty, Type::Int | Type::Bigint | Type::String) {
            out.push(format!(
                "is a {}, and a `counter` numbers an int, a bigint or a string",
                field.ty.name()
            ));
        }
        if field.ty != Type::String && (self.prefix.is_some() || self.digits.is_some()) {
            out.push("has a `counter` with a `prefix` or `digits`, which a string has".to_owned());
        }
        if self.from < 1 {
            out.push("has a `counter` from a number under 1".to_owned());
        }
        let prefix = self.prefix.as_deref().unwrap_or_default();
        let plain = |c: char| c.is_ascii_alphanumeric() || " -_./#".contains(c);
        if !prefix.chars().all(plain) {
            out.push(
                "has a `counter` whose `prefix` is more than letters, digits, spaces and `-_./#`"
                    .to_owned(),
            );
        }
        if self
            .digits
            .is_some_and(|digits| !(1..=MOST_DIGITS).contains(&digits))
        {
            out.push(format!(
                "has a `counter` with `digits` that are not 1 to {MOST_DIGITS}"
            ));
        }
        let longest = u32::try_from(prefix.len())
            .unwrap_or(u32::MAX)
            .saturating_add(MOST_DIGITS);
        if field.ty == Type::String && field.longest() < longest {
            out.push(format!(
                "has a `max` of {}, and its `counter` may grow to {longest} characters",
                field.longest()
            ));
        }
        if field.optional || field.default.is_some() {
            out.push(
                "has a `counter`, which gives every row a value: take out `optional` and `default`"
                    .to_owned(),
            );
        }
        if field.is_ruled() || field.set_by.is_some() {
            out.push(
                "has a `counter`, and no one posts it: take out its rules and `set_by`".to_owned(),
            );
        }
        out
    }

    /// Its text in a spec.
    pub(crate) fn text(&self) -> String {
        let mut parts = vec![format!("from = {}", self.from)];
        if let Some(prefix) = &self.prefix {
            parts.push(format!("prefix = {}", spec::quote(prefix)));
        }
        if let Some(digits) = self.digits {
            parts.push(format!("digits = {digits}"));
        }
        if let Some(by) = &self.by {
            parts.push(format!("by = {}", spec::quote(by)));
        }
        format!("{{ {} }}", parts.join(", "))
    }
}

impl Field {
    /// Takes what `word` of a `--field` line says of it beside its type and
    /// that type's argument: `optional`, `lower`, `email`, `search`, `app`, `min(<limit>)`,
    /// `max(<limit>)`, `check(<Name>)`, `required_if(<field>,<value>,<value>)`, `read(<role>,<role>)`, `write(<role>,<role>)` (a
    /// file's), `label(<text>)`,
    /// `currency(<code>)`, `unit(<text>)`, `counter`, `counter(<from>)` or
    /// `counter(<prefix>,<digits>)`. False for a word that is none of them. A
    /// pattern is written in the spec, for a shell would read it too, and so
    /// are an enum's `labels`.
    ///
    /// # Errors
    ///
    /// Why what is in the brackets cannot be read.
    pub(crate) fn say(&mut self, word: &str) -> Result<bool, String> {
        let (key, given) = match word.split_once('(') {
            Some((key, rest)) => (key, rest.strip_suffix(')')),
            None => (word, None),
        };
        match (key, given) {
            ("optional", None) => self.optional = true,
            ("lower", None) => self.lower = true,
            ("email", None) => self.email = true,
            ("search", None) => self.choices = Some(Offer::Search),
            ("required_if", Some(text)) => self.required_if = Some(When::read(text)),
            ("app", None) => self.set_by = Some(Setter::App),
            ("min", Some(limit)) => self.min = Some(Limit::read(limit)),
            ("max", Some(limit)) => self.max = Some(Limit::read(limit)),
            ("check", Some(name)) => self.check = Some(name.to_owned()),
            ("label", Some(text)) => self.label = Some(text.to_owned()),
            ("currency", Some(code)) => self.currency = Some(code.to_owned()),
            ("unit", Some(text)) => self.unit = Some(text.to_owned()),
            ("largest", Some(size)) => self.largest = Some(size.to_owned()),
            ("most", Some(count)) => {
                let most = count
                    .parse()
                    .map_err(|_| format!("`most({count})` is not a whole number"))?;
                self.most = Some(most);
            }
            ("read", Some(roles)) => self.read = Some(Access::parse(roles)),
            ("write", Some(roles)) => self.write = Some(Access::parse(roles)),
            ("counter", given) if given.is_some() || word == "counter" => {
                self.counter = Some(Counter::read(given.unwrap_or("1"))?);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Whether it is a reference whose control searches the rows it may name.
    pub(crate) fn searches(&self) -> bool {
        self.ty == Type::Reference && self.choices == Some(Offer::Search)
    }

    /// Whether a form posts it: neither the app nor a counter sets it.
    pub(crate) const fn is_posted(&self) -> bool {
        self.set_by.is_none() && self.counter.is_none() && !file::is_files(self.ty)
    }

    /// Whether its spec holds its values to more than their type.
    const fn is_ruled(&self) -> bool {
        self.min.is_some()
            || self.pattern.is_some()
            || self.lower
            || self.email
            || self.check.is_some()
            || self.required_if.is_some()
    }

    /// A number its limits let through: its least, or the most of one with no
    /// least under 1. It is for a form, so a year that moves is the year 2000
    /// or the one named beside it.
    pub(crate) fn least(&self) -> String {
        let digits = |limit: &Limit| match limit {
            Limit::Number(number) => Some(number.to_string()),
            Limit::Text(text) if is_decimal(text) => Some(text.clone()),
            Limit::Text(_) => None,
        };
        let most = self
            .max
            .as_ref()
            .filter(|most| most.value().is_some_and(|most| most < 1.0));
        self.min
            .as_ref()
            .and_then(digits)
            .or_else(|| most.and_then(digits))
            .unwrap_or_else(|| if self.is_by_year() { "2000" } else { "1" }.to_owned())
    }

    /// Whether a rule of it moves with the year.
    pub(crate) fn is_by_year(&self) -> bool {
        [&self.min, &self.max]
            .into_iter()
            .flatten()
            .any(|limit| limit.years().is_some())
    }

    /// The `use` line its rules need beside the check's; none for most.
    pub(crate) fn rule_use(&self) -> Option<&'static str> {
        self.is_by_year()
            .then_some("use laravel::validation::Rule;")
    }

    /// Laravel's rules for what its spec says beside its type, in order.
    pub(crate) fn rules(&self) -> Vec<String> {
        let mut out = Vec::new();
        out.extend(self.required_if.as_ref().map(When::rule));
        if self.email {
            out.push("email".to_owned());
        }
        let most = self.max.as_ref().filter(|_| self.ty != Type::String);
        let ends = [(self.min.as_ref(), End::Least), (most, End::Most)];
        for (limit, end) in ends {
            out.extend(limit.map(|limit| limit.rule(end)));
        }
        if let Some(pattern) = &self.pattern {
            out.push(format!("regex(r#\"\\A(?:{pattern})\\z\"#)"));
        }
        out.extend(self.check.as_ref().map(|check| format!("checks::{check}")));
        out
    }

    /// Why what its spec says beside its type cannot be, each to follow
    /// ``field `<name>` ``.
    pub(crate) fn rule_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let ty = self.ty;
        let is_text = matches!(ty, Type::String | Type::Text);
        for (key, limit) in [("min", &self.min), ("max", &self.max)] {
            let Some(limit) = limit else { continue };
            // A string's `max` is its longest length.
            if key == "max" && ty == Type::String && matches!(limit, Limit::Number(_)) {
                continue;
            }
            if !limit.fits(ty) {
                out.push(format!(
                    "is a {}, and `{key} = {limit}` is no limit of one: an int takes a whole \
                     number or `\"this_year+1\"`, a bigint a whole number, a decimal also its \
                     digits as a text, and a string a `max` alone, its longest length",
                    ty.name()
                ));
            }
        }
        let (least, most) = (
            self.min.as_ref().and_then(Limit::value),
            self.max.as_ref().and_then(Limit::value),
        );
        if ty != Type::String && least.zip(most).is_some_and(|(least, most)| least > most) {
            out.push("has a `min` above its `max`".to_owned());
        }
        if self.check.is_some() && !is_text && !matches!(ty, Type::Date | Type::Time) {
            out.push(format!(
                "is a {}, and `check` belongs to a string, a text, a date or a time",
                ty.name()
            ));
        }
        for (key, given) in [("pattern", self.pattern.is_some()), ("lower", self.lower)] {
            if given && !is_text {
                out.push(format!(
                    "is a {}, and `{key}` belongs to a string or a text",
                    ty.name()
                ));
            }
        }
        if self.choices.is_some() && ty != Type::Reference {
            out.push(format!(
                "is a {}, and `choices` belongs to a reference",
                ty.name()
            ));
        }
        if self.email && ty != Type::String {
            out.push(format!(
                "is a {}, and `email` belongs to a string",
                ty.name()
            ));
        } else if self.email && usize::try_from(self.longest()).is_ok_and(|max| max < ADDRESS.len())
        {
            out.push(format!(
                "has a `max` of {}, and no address is shorter than `{ADDRESS}`",
                self.longest()
            ));
        }
        if self
            .pattern
            .as_ref()
            .is_some_and(|pattern| pattern.contains("\"#") || pattern.chars().any(char::is_control))
        {
            out.push("has a `pattern` with a `\"#` or a control character in it".to_owned());
        }
        if self.set_by.is_some() {
            if self.is_ruled() || (ty != Type::String && self.max.is_some()) {
                out.push("is set by the app, and its rules are a form's: take them out".to_owned());
            }
            if !self.optional && self.default.is_none() && self.counter.is_none() {
                out.push(
                    "is set by the app, and a form makes the row without it: give it \
                     `optional = true` or a `default`"
                        .to_owned(),
                );
            }
        }
        if let Some(counter) = &self.counter {
            out.extend(counter.problems(self));
        }
        out
    }
}
