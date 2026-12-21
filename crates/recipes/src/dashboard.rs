//! The `dashboard` recipe: the `[[panels]]` of a page's spec. `ignibyte
//! make:dashboard <Name> --panel …` gives the app a page of panels, each a number
//! or a chart of one entity's rows: how many, what a field of them adds up to, its
//! average, or the days from one date to another. Their queries are generated, and
//! read the rows as they were at one moment.

use serde::Deserialize;
use serde::Serialize;
use toml::Table;
use toml::Value;

use crate::compose;
use crate::compose::Block;
use crate::crud;
use crate::crud::Listed;
use crate::crud::Reference;
use crate::entity;
use crate::entity::Field;
use crate::entity::Spec;
use crate::entity::Type;
use crate::export::Offered;
use crate::module;
use crate::page::Page;
use crate::role::Access;
use crate::rules;

/// The component that draws a panel.
const COMPONENT: &str = "Panel";

/// What begins the value a panel's component reads: `panels.sold`.
const PANELS: &str = "panels.";

/// The names a panel may not have: those the generated half, or an answer, has.
const TAKEN: [&str; 4] = ["alone", "only", "panel", "read"];

/// The months a chart shows when its panel does not say.
const MONTHS: i32 = 12;

/// The most months one may show.
const MOST_MONTHS: i32 = 24;

/// The groups a chart shows when its panel does not say.
const GROUPS: i32 = 8;

/// The most groups one may show.
const MOST_GROUPS: i32 = 20;

/// What a `by` or a `during` of months starts with.
const MONTH: &str = "month:";

/// What a `during` of the range the reader chooses starts with.
const RANGE: &str = "range:";

/// What a `during` of the last twelve months, this one among them, starts with.
const YEAR: &str = "year:";

/// The component of the form that chooses the range.
const RANGE_FORM: &str = "RangeForm";

/// What an argument for a panel looks like.
const FORM: &str = "`<name> <show> of <Entity>`, then pairs of `by`, `during`, `as`, `only`, \
                    `last` and `good` with what each is, `label` with the words of its title, and \
                    `live` last for one that is read again as its rows are written";

/// The keys of a panel's line after its entity, which end a `label`'s words.
const KEYS: [&str; 7] = ["by", "during", "as", "only", "last", "good", "label"];

/// How a panel is drawn.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Look {
    /// One number.
    Number,
    /// A column a month.
    Columns,
    /// A line from month to month.
    Line,
    /// A bar a group.
    Bars,
}

/// Which way is good for a number.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Good {
    /// More is.
    Up,
    /// Fewer is.
    Down,
}

/// One of the `[[panels]]` of a page's spec.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Panel {
    /// Its name, in snake case.
    name: String,
    /// Its title; the name in words when left out.
    label: Option<String>,
    /// The entity whose rows it counts.
    entity: String,
    /// What it says of them: `count`, `sum:<field>`, `average:<field>`, or
    /// `days:<date>` or `days:<date>..<date>`.
    show: String,
    /// What it groups them by: `month:<date>`, or a field.
    by: Option<String>,
    /// The date that puts a row in this month, for a number beside last month's,
    /// `month:<date>`; or in the range of days the reader chooses, `range:<date>`.
    during: Option<String>,
    /// How it is drawn: a number, or with a `by` columns for months and bars for
    /// a field.
    #[serde(rename = "as")]
    look: Option<Look>,
    /// The rows it counts alone: `<field>:<value>,<value>`, of an enum.
    only: Option<String>,
    /// The months it shows, or the most groups.
    last: Option<i32>,
    /// Which way is good, which a number beside last month's says by its color.
    good: Option<Good>,
    /// Whether it is read again on every open page when one of its rows is
    /// written.
    #[serde(default)]
    live: bool,
}

/// What a panel says of the rows it counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show<'spec> {
    /// How many there are.
    Count,
    /// What a field of them adds up to.
    Sum(&'spec str),
    /// A field's average.
    Average(&'spec str),
    /// The days from a date to another, or to today, on average.
    Days(&'spec str, Option<&'spec str>),
}

impl<'spec> Show<'spec> {
    /// What `text` says; none when it is none of them.
    fn of(text: &'spec str) -> Option<Self> {
        match text.split_once(':') {
            None => (text == "count").then_some(Self::Count),
            Some(("sum", field)) => Some(Self::Sum(field)),
            Some(("average", field)) => Some(Self::Average(field)),
            Some(("days", dates)) => Some(match dates.split_once("..") {
                Some((since, until)) => Self::Days(since, Some(until)),
                None => Self::Days(dates, None),
            }),
            Some(_) => None,
        }
    }

    /// The fields it reads.
    fn fields(self) -> Vec<&'spec str> {
        match self {
            Self::Count => Vec::new(),
            Self::Sum(field) | Self::Average(field) => vec![field],
            Self::Days(since, until) => std::iter::once(since).chain(until).collect(),
        }
    }
}

/// What a dashboard's templates are given.
#[derive(Debug, Serialize)]
pub(crate) struct View<'page> {
    /// The page.
    #[serde(flatten)]
    page: &'page Page,
    /// Its panels.
    panels: Vec<Shown>,
    /// Whether one of them counts the rows of who opens it alone.
    owned: bool,
    /// Whether one of them is live.
    live: bool,
    /// Whether one of them counts the range the reader chooses.
    ranged: bool,
    /// The `use` lines of the standard library.
    std: Vec<String>,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// What it names of what every dashboard shares, as a `use` list's inside.
    shown: String,
    /// The models it names, as a `use` list.
    models: String,
    /// The exports it offers, a button each.
    exports: Vec<Offered>,
}

/// One panel, as its template is given it.
#[derive(Debug, Serialize)]
struct Shown {
    /// Its name.
    name: String,
    /// The name of its constant.
    constant: String,
    /// Its title, as a Rust string.
    label: String,
    /// What its query is of, as a sentence.
    about: String,
    /// The variant of its look.
    look: &'static str,
    /// What its numbers count, as a page's `Unit`.
    unit: String,
    /// The digits after the point.
    places: u32,
    /// The months or the groups it shows.
    last: i32,
    /// What they are, as a Rust string.
    group: String,
    /// Whether its groups add up.
    adds_up: bool,
    /// The variant of which way is good.
    good: &'static str,
    /// The entity's model.
    model: String,
    /// The column of a row's owner; none when the rows are everyone's.
    owned: Option<String>,
    /// The condition of the rows it counts alone.
    only: Option<String>,
    /// The date its months are of.
    by_month: Option<String>,
    /// The date that puts a row in the range the reader chooses; none when it
    /// counts no range.
    ranged: Option<String>,
    /// The date that puts a row in the last twelve months; none when it counts
    /// rows of any time.
    year: Option<String>,
    /// What gives the two ends of them: `days` or `moments`.
    between: &'static str,
    /// The columns that must have a value.
    present: Vec<String>,
    /// What is counted, as an expression.
    amount: String,
    /// The type of that.
    rust: &'static str,
    /// The struct its rows are read into.
    read: &'static str,
    /// The day a span begins, as an expression, and the one it ends.
    since: String,
    /// The same of its end; none when it goes on.
    until: Option<String>,
    /// The column it is grouped by.
    column: String,
    /// The type of that.
    key: &'static str,
    /// What names a group, as a Rust closure of its value.
    called: String,
    /// The rows it refers to, when it is a reference.
    reference: Option<Reference>,
    /// The rows whose date its days begin on, when that is a date of another row.
    through: Option<Through>,
    /// Whether it is read again as its rows are written.
    live: bool,
}

/// The rows a reference names, whose date a span of days begins on.
#[derive(Debug, Serialize)]
struct Through {
    /// The column of the reference.
    column: String,
    /// The model of the rows it names.
    model: String,
    /// Their date, as an expression of a day.
    since: String,
}

impl Panel {
    /// The panel `text` describes, as `--panel` takes one: [`FORM`].
    ///
    /// # Errors
    ///
    /// One line when it is not that form.
    pub(crate) fn from_line(text: &str) -> Result<Self, String> {
        let mut words: Vec<&str> = text.split_whitespace().collect();
        let refused = || format!("the panel `{text}` is not one: {FORM}");
        let live = words.last() == Some(&"live");
        if live {
            words.pop();
        }
        let [name, show, "of", entity, pairs @ ..] = words.as_slice() else {
            return Err(refused());
        };
        let mut given = Table::new();
        if live {
            given.insert("live".to_owned(), Value::Boolean(true));
        }
        for (key, value) in [("name", name), ("show", show), ("entity", entity)] {
            given.insert(key.to_owned(), Value::String((*value).to_owned()));
        }
        let mut rest = pairs.iter();
        while let Some(key) = rest.next() {
            let value = if *key == "label" {
                // A title is its words up to the next key.
                let mut words = Vec::new();
                while let Some(word) = rest.as_slice().first().filter(|word| !KEYS.contains(word)) {
                    words.push(*word);
                    rest.next();
                }
                Value::String(words.join(" "))
            } else {
                let Some(value) = rest.next() else {
                    return Err(refused());
                };
                match value.parse::<i64>() {
                    Ok(number) if *key == "last" => Value::Integer(number),
                    _ => Value::String((*value).to_owned()),
                }
            };
            if value.as_str() == Some("") {
                return Err(refused());
            }
            if given.insert((*key).to_owned(), value).is_some() {
                return Err(format!("the panel `{text}` has two of `{key}`"));
            }
        }
        given
            .try_into()
            .map_err(|error: toml::de::Error| format!("{}: {}", refused(), error.message()))
    }

    /// Its table, as a command writes it.
    fn text(&self) -> String {
        let mut out = "\n[[panels]]\n".to_owned();
        let look = self.look.map(|look| match look {
            Look::Number => "number",
            Look::Columns => "columns",
            Look::Line => "line",
            Look::Bars => "bars",
        });
        let good = self.good.map(|good| match good {
            Good::Up => "up",
            Good::Down => "down",
        });
        let lines = [
            ("name", Some(self.name.as_str())),
            ("label", self.label.as_deref()),
            ("entity", Some(self.entity.as_str())),
            ("show", Some(self.show.as_str())),
            ("by", self.by.as_deref()),
            ("during", self.during.as_deref()),
            ("as", look),
            ("only", self.only.as_deref()),
            ("good", good),
        ];
        for (key, value) in lines {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {}\n", entity::quote(value)));
            }
        }
        if let Some(last) = self.last {
            out.push_str(&format!("last = {last}\n"));
        }
        if self.live {
            out.push_str("live = true\n");
        }
        out
    }

    /// The date its months are of, when it has months.
    fn month(&self) -> Option<&str> {
        let by = self.by.as_deref().or(self.during.as_deref())?;
        by.strip_prefix(MONTH)
    }

    /// The date that puts a row in the range the reader chooses, when it counts
    /// one.
    fn range(&self) -> Option<&str> {
        self.during.as_deref()?.strip_prefix(RANGE)
    }

    /// The date that puts a row in the last twelve months, when it counts those
    /// alone.
    fn year(&self) -> Option<&str> {
        self.during.as_deref()?.strip_prefix(YEAR)
    }

    /// Whether it is a number beside last month's.
    fn is_beside(&self) -> bool {
        self.during
            .as_deref()
            .is_some_and(|during| during.starts_with(MONTH))
    }

    /// The field it groups its rows by; none when that is a month or nothing.
    fn group(&self) -> Option<&str> {
        self.by.as_deref().filter(|by| !by.starts_with(MONTH))
    }

    /// How it is drawn.
    fn look(&self) -> Look {
        self.look.unwrap_or(match &self.by {
            None => Look::Number,
            Some(by) if by.starts_with(MONTH) => Look::Columns,
            Some(_) => Look::Bars,
        })
    }

    /// The field it counts some rows alone by, and the values they have.
    fn kept(&self) -> Option<(&str, Vec<&str>)> {
        let (field, values) = self.only.as_deref()?.split_once(':')?;
        Some((field, values.split(',').collect()))
    }

    /// Every field it names.
    fn named(&self) -> Vec<&str> {
        let shown = Show::of(&self.show).map(Show::fields).unwrap_or_default();
        shown
            .into_iter()
            .map(|field| through(field).map_or(field, |(reference, _)| reference))
            .chain(self.month())
            .chain(self.range())
            .chain(self.year())
            .chain(self.group())
            .chain(self.kept().map(|(field, _)| field))
            .collect()
    }

    /// What in its `by` and its `during` together is refused, one line each.
    fn during_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.by.is_some() && self.is_beside() {
            out.push(
                "it has a `by` and a `during` of months: a chart, or a number beside last month's"
                    .to_owned(),
            );
        }
        if self.during.is_some()
            && !self.is_beside()
            && self.range().is_none()
            && self.year().is_none()
        {
            out.push(
                "its `during` is not `month:<date>`, `range:<date>` or `year:<date>`".to_owned(),
            );
        }
        let by_month = self.by.as_deref().and_then(|by| by.strip_prefix(MONTH));
        if by_month.is_some() && self.year().is_some() {
            out.push(
                "it is by month over the last twelve months: its `last` says how many months a \
                 chart by month shows, so take out the `during`"
                    .to_owned(),
            );
        }
        if let (Some(month), Some(range)) = (by_month, self.range())
            && month != range
        {
            out.push(format!(
                "it is by `month:{month}` over a range of `{range}`: its months are of the range's \
                 date"
            ));
        }
        if self.range().is_some() && by_month.is_some() && self.last.is_some() {
            out.push("it has a `last`, and its range says its months: take it out".to_owned());
        }
        out
    }

    /// What in it is refused whatever the app has, one line each.
    fn own_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let is_taken = TAKEN.contains(&self.name.as_str()) || rules::is_keyword(&self.name);
        if !rules::is_snake(&self.name) || is_taken {
            out.push(
                "its name is not one: snake case, and no word the generated code has".to_owned(),
            );
        }
        if self
            .label
            .as_deref()
            .is_some_and(|label| !rules::is_label(label))
        {
            out.push("its `label` is not one: letters, digits, spaces and `-`".to_owned());
        }
        if Show::of(&self.show).is_none() {
            out.push(format!(
                "it shows `{}`, which is none of `count`, `sum:<field>`, `average:<field>`, \
                 `days:<date>` and `days:<date>..<date>`",
                self.show
            ));
        }
        out.extend(self.during_problems());
        if self.only.is_some() && self.kept().is_none() {
            out.push("its `only` is not `<field>:<value>,<value>`".to_owned());
        }
        if let Some(Show::Days(since, until)) = Show::of(&self.show) {
            if self.by.is_some() || self.is_beside() {
                out.push(
                    "it shows `days`, which is one number: take out its `by`, and a `during` of \
                     months"
                        .to_owned(),
                );
            }
            match until {
                Some(until) if through(until).is_some() => out.push(format!(
                    "it ends on `{until}`, of another row: a span ends on a date of the row's own"
                )),
                None if through(since).is_some() => out.push(format!(
                    "it begins on `{since}`, of another row, so it ends on a date of the row's \
                     own: `days:{since}..<date>`"
                )),
                _ => {}
            }
        }
        let is_month = self.by.is_some() && self.month().is_some();
        let fits = match self.look() {
            Look::Number => self.by.is_none(),
            Look::Columns | Look::Line => is_month,
            Look::Bars => self.group().is_some(),
        };
        if !fits {
            out.push(
                "it is not drawn so: `number` has no `by`, `columns` and `line` are by \
                 `month:<date>`, and `bars` by a field"
                    .to_owned(),
            );
        }
        let most = if is_month { MOST_MONTHS } else { MOST_GROUPS };
        match self.last {
            Some(_) if self.by.is_none() => {
                out.push("it has a `last`, which is a chart's: take it out".to_owned());
            }
            Some(last) if !(2..=most).contains(&last) => {
                out.push(format!("its `last` is {last}, and it shows 2 to {most}"));
            }
            _ => {}
        }
        if self.good.is_some() && !self.is_beside() {
            out.push(
                "it has a `good`, which is said of a number beside last month's: give it a \
                 `during month:<date>`"
                    .to_owned(),
            );
        }
        out
    }

    /// Why a panel on a page for `access` cannot count the rows of `spec`, which
    /// is at `path` and one of `all`, one line each.
    fn misfits(&self, path: &str, spec: &Spec, access: &Access, all: &[Listed<'_>]) -> Vec<String> {
        let mut out = Vec::new();
        let name = &spec.name;
        if let Some(module) = module::of(path) {
            out.push(format!(
                "`{name}` is the module `{module}`'s, and a module's tables are its own"
            ));
        }
        if *access == Access::Anyone && spec.owner.is_some() {
            out.push(format!(
                "the rows of `{name}` are their owners', so `access` is `user`: not anyone may count \
                 them"
            ));
        }
        if let Some(shared) = spec
            .access
            .as_ref()
            .filter(|shared| !access.is_within(&shared.read))
        {
            out.push(format!(
                "`access` is {access}, and who may read `{name}` is {}: the page would tell others \
                 of its rows",
                shared.read
            ));
        }
        let private = crud::private(spec, access);
        for field in self.named() {
            if private.iter().any(|one| one.name == field) {
                out.push(format!(
                    "the field `{field}` is for some roles alone, and a number tells of it: let no \
                     one open the page who may not see it"
                ));
            }
        }
        let is_date =
            |field: &str| matches!(type_of(spec, field), Some(Type::Date | Type::Datetime));
        let is_number = |field: &str| {
            matches!(
                type_of(spec, field),
                Some(Type::Int | Type::Bigint | Type::Decimal)
            )
        };
        match Show::of(&self.show) {
            Some(Show::Sum(field) | Show::Average(field)) if !is_number(field) => {
                out.push(format!("`{field}` is no number of `{name}`'s"));
            }
            Some(days @ Show::Days(..)) => {
                for field in days.fields() {
                    match through(field) {
                        Some((reference, date)) => {
                            out.extend(unreferred(spec, reference, date, access, all));
                        }
                        None if !is_date(field) => {
                            out.push(format!("`{field}` is no date of `{name}`'s"));
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        let dates = self
            .month()
            .into_iter()
            .chain(self.range())
            .chain(self.year());
        let mut dates: Vec<&str> = dates.filter(|field| !is_date(field)).collect();
        dates.dedup();
        out.extend(
            dates
                .into_iter()
                .map(|field| format!("`{field}` is no date of `{name}`'s")),
        );
        if let Some(by) = self.group() {
            out.extend(ungrouped(spec, by, all).map(|why| format!("it is by `{by}`, which {why}")));
        }
        if let Some((field, values)) = self.kept() {
            let held = spec
                .field(field)
                .filter(|held| held.ty == Type::Enum)
                .and_then(|held| held.values.as_ref());
            match held {
                None => out.push(format!(
                    "its `only` is of `{field}`, which is no enum of `{name}`'s"
                )),
                Some(held) => {
                    let unknown = values
                        .iter()
                        .filter(|one| !held.iter().any(|value| value == *one));
                    out.extend(unknown.map(|one| format!("`{one}` is no value of `{field}`")));
                }
            }
        }
        out
    }

    /// What its template is given, of the rows of `spec`, one of `all`; none when
    /// it names what is not there, which [`problems`] has said.
    fn view(&self, spec: &Spec, all: &[Listed<'_>]) -> Option<Shown> {
        let show = Show::of(&self.show)?;
        let of = |field: &str| spec.field(field);
        let Counted {
            amount,
            rust,
            unit,
            places,
        } = counted(show, spec)?;
        let (since, until, through) = spanned(show, spec, all)?;
        let group = self.group().and_then(|by| Some((by, of(by)?)));
        let reference = group.and_then(|(by, field)| crud::reference(by, field, all));
        let months = if self.is_beside() { 2 } else { MONTHS };
        let last = self.last.unwrap_or(if self.month().is_some() {
            months
        } else {
            GROUPS
        });
        let heading = group.map_or_else(|| "Month".to_owned(), |(by, field)| field.called(by));
        let only = self.kept().map(|(name, values)| {
            let ty = entity::enum_name(spec, name);
            let values: Vec<String> = values
                .iter()
                .map(|value| format!("{ty}::{}", rules::pascal(value)))
                .collect();
            format!("{}::{name}.is_in([{}])", spec.name, values.join(", "))
        });
        let by_month = self.month();
        Some(Shown {
            constant: self.name.to_uppercase(),
            label: entity::quote(&self.called()),
            about: self.about(show, &spec.name),
            look: match self.look() {
                Look::Number => "Number",
                Look::Columns => "Columns",
                Look::Line => "Line",
                Look::Bars => "Bars",
            },
            unit,
            places,
            last,
            group: entity::quote(&heading),
            adds_up: matches!(show, Show::Count | Show::Sum(_)),
            good: match self.good {
                None => "Neither",
                Some(Good::Up) => "Up",
                Some(Good::Down) => "Down",
            },
            model: spec.name.clone(),
            owned: spec.owner.as_ref().map(|owner| format!("{owner}_id")),
            only,
            between: match by_month
                .or(self.range())
                .or(self.year())
                .and_then(|name| type_of(spec, name))
            {
                Some(Type::Datetime) => "moments",
                _ => "days",
            },
            by_month: by_month.map(str::to_owned),
            ranged: self.range().map(str::to_owned),
            year: self.year().map(str::to_owned),
            // A row with no day it began on took no days.
            present: match show {
                Show::Days(since, _) if of(since).is_some_and(|field| field.optional) => {
                    vec![since.to_owned()]
                }
                _ => Vec::new(),
            },
            amount,
            rust,
            read: match (show, by_month, group) {
                (Show::Days(..), _, _) if through.is_some() => "Referred",
                (Show::Days(..), _, _) => "Span",
                (_, Some(_), _) => "Monthly",
                (_, None, Some(_)) => "Grouped",
                (_, None, None) => "Single",
            },
            since,
            until,
            column: group
                .map(|(by, field)| field.column(by))
                .unwrap_or_default(),
            key: match group.map(|(_, field)| field.ty) {
                Some(Type::Bool) => "bool",
                Some(Type::Reference) => "u64",
                _ => "String",
            },
            called: group.map(|(_, field)| called(field)).unwrap_or_default(),
            reference,
            through,
            live: self.live,
            name: self.name.clone(),
        })
    }

    /// What it counts, `show` of the rows of the entity `entity`, as a sentence.
    fn about(&self, show: Show<'_>, entity: &str) -> String {
        let what = match show {
            Show::Count => format!("How many rows of `{entity}` there are"),
            Show::Sum(field) => format!("What `{field}` of the rows of `{entity}` adds up to"),
            Show::Average(field) => format!("The average `{field}` of the rows of `{entity}`"),
            Show::Days(since, until) => format!(
                "The average days of the rows of `{entity}` from `{since}` to {}",
                until.map_or_else(|| "today".to_owned(), |until| format!("`{until}`"))
            ),
        };
        let only = self
            .kept()
            .map(|(field, values)| format!(" whose `{field}` is `{}`", values.join("` or `")))
            .unwrap_or_default();
        let by = match (self.month(), self.group(), self.range()) {
            (Some(date), _, Some(_)) => {
                format!(", each month by `{date}` of the range the reader chooses")
            }
            (None, group, Some(date)) => {
                let by = group
                    .map(|field| format!(" by `{field}`,"))
                    .unwrap_or_default();
                format!(",{by} whose `{date}` is in the range the reader chooses")
            }
            (Some(date), _, None) if self.is_beside() => {
                format!(", this month by `{date}`, beside last month")
            }
            (Some(date), _, None) => format!(", each month by `{date}`"),
            (None, Some(field), None) => format!(", by `{field}`"),
            (None, None, None) => String::new(),
        };
        let year = self
            .year()
            .map(|date| format!(", whose `{date}` is in the last twelve months"))
            .unwrap_or_default();
        format!("{what}{only}{by}{year}.")
    }

    /// Its title.
    fn called(&self) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| rules::sentence(&self.name))
    }
}

/// What names a group of rows whose `field` has one value, as a Rust closure of
/// that value: an enum's label, `Yes` or `No`, or the text itself.
fn called(field: &Field) -> String {
    match field.ty {
        Type::Bool => "|part: bool| if part { \"Yes\" } else { \"No\" }.to_owned()".to_owned(),
        Type::Enum => {
            let arms: Vec<String> = field
                .values
                .iter()
                .flatten()
                .map(|value| {
                    format!(
                        "{} => {}",
                        entity::quote(value),
                        entity::quote(&field.value_label(value))
                    )
                })
                .collect();
            format!(
                "|part: String| match part.as_str() {{ {}, _ => part.as_str() }}.to_owned()",
                arms.join(", ")
            )
        }
        _ => "|part: String| part".to_owned(),
    }
}

/// What a panel counts, and how it is written.
struct Counted {
    /// The expression of it.
    amount: String,
    /// Its Rust type.
    rust: &'static str,
    /// What it counts, as a page's `Unit`.
    unit: String,
    /// The digits after the point.
    places: u32,
}

/// What `show` counts of the rows of `spec`; none when it names a field there is not.
fn counted(show: Show<'_>, spec: &Spec) -> Option<Counted> {
    let of = |field: &str| spec.field(field);
    let (amount, rust, unit, places) = match show {
        Show::Count => (
            "col(\"*\").count()".to_owned(),
            "i64",
            "Unit::Plain".to_owned(),
            0,
        ),
        Show::Sum(name) => {
            let field = of(name)?;
            let rust = if field.ty == Type::Int {
                "i64"
            } else {
                "Decimal"
            };
            (
                format!("col(\"{name}\").sum()"),
                rust,
                field.counts(),
                field.scale.unwrap_or_default(),
            )
        }
        Show::Average(name) => {
            let field = of(name)?;
            (
                format!("col(\"{name}\").avg()"),
                "Decimal",
                field.counts(),
                field.scale.unwrap_or(1),
            )
        }
        Show::Days(..) => (String::new(), "i64", "Unit::Of(\"days\")".to_owned(), 1),
    };
    Some(Counted {
        amount,
        rust,
        unit,
        places,
    })
}

/// The type of the field `name` of `spec`, or of when a row was made or changed.
fn type_of(spec: &Spec, name: &str) -> Option<Type> {
    match name {
        "created_at" | "updated_at" => Some(Type::Datetime),
        _ => spec.field(name).map(|field| field.ty),
    }
}

/// The day a span of `show` begins and the one it ends, as expressions, and the
/// rows whose date it begins on when that is a date of another row; none when
/// it names what is not among `all`.
fn spanned(
    show: Show<'_>,
    spec: &Spec,
    all: &[Listed<'_>],
) -> Option<(String, Option<String>, Option<Through>)> {
    let day = |name: &str| match type_of(spec, name) {
        Some(Type::Datetime) => format!("col(\"{name}\").date()"),
        _ => format!("col(\"{name}\")"),
    };
    let Show::Days(since, until) = show else {
        return Some((String::new(), None, None));
    };
    let referred = match through(since) {
        Some((name, date)) => Some(referred(spec, name, date, all)?),
        None => None,
    };
    Some((day(since), until.map(day), referred))
}

/// The reference and the date of `date` when it is `<reference>.<date>`: the date
/// of the row the reference names.
fn through(date: &str) -> Option<(&str, &str)> {
    date.split_once('.')
}

/// The rows the reference `name` of `spec`, one of `all`, names, whose `date` a
/// span begins on; none when it names what is not there, which [`unreferred`]
/// has said.
fn referred(spec: &Spec, name: &str, date: &str, all: &[Listed<'_>]) -> Option<Through> {
    let field = spec.field(name)?;
    let to = field.to.as_deref()?;
    let (_, target) = all.iter().find(|(_, one)| one.name == to)?;
    let since = match type_of(target, date)? {
        Type::Datetime => format!("col(\"{date}\").date()"),
        _ => format!("col(\"{date}\")"),
    };
    Some(Through {
        column: field.column(name),
        model: target.name.clone(),
        since,
    })
}

/// Why a span of the rows of `spec` cannot begin on the date `date` of the row
/// its reference `name` names, on a page for `access`, one line each.
fn unreferred(
    spec: &Spec,
    name: &str,
    date: &str,
    access: &Access,
    all: &[Listed<'_>],
) -> Vec<String> {
    let entity = &spec.name;
    let Some(field) = spec.field(name).filter(|field| field.ty == Type::Reference) else {
        return vec![format!("`{name}` is no reference of `{entity}`'s")];
    };
    let to = field.to.as_deref().unwrap_or_default();
    let Some((path, target)) = all.iter().find(|(_, one)| one.name == to) else {
        return vec![format!(
            "`{name}` refers to `{to}`, which is no entity of the app's, with no date a panel may \
             read"
        )];
    };
    let mut out = Vec::new();
    if module::of(path).is_some() {
        out.push(format!(
            "`{name}` refers to `{to}`, a module's, and a module's tables are its own"
        ));
    }
    if !matches!(type_of(target, date), Some(Type::Date | Type::Datetime)) {
        out.push(format!("`{date}` is no date of `{to}`'s"));
    }
    if let Some(shared) = target
        .access
        .as_ref()
        .filter(|shared| !access.is_within(&shared.read))
    {
        out.push(format!(
            "`access` is {access}, and who may read `{to}` is {}: the page would tell others of \
             its rows",
            shared.read
        ));
    }
    if target.owner.is_some() && spec.owner.is_none() {
        out.push(format!(
            "`{name}` is a `{to}`, whose rows are their owners', and these are everyone's"
        ));
    }
    if crud::private(target, access)
        .iter()
        .any(|one| one.name == date)
    {
        out.push(format!(
            "the field `{date}` of `{to}` is for some roles alone, and a number tells of it: let \
             no one open the page who may not see it"
        ));
    }
    out
}

/// Why the rows of `spec` cannot be grouped by the field `name`, to follow its
/// name; none when they can.
fn ungrouped(spec: &Spec, name: &str, all: &[Listed<'_>]) -> Option<String> {
    let Some(field) = spec.field(name) else {
        return Some(format!("is no field of `{}`", spec.name));
    };
    let reference = || crud::reference(name, field, all);
    match field.ty {
        Type::Enum | Type::Bool | Type::String => None,
        Type::Reference if spec.owner.as_deref() == Some(name) => {
            Some("is the owner, who is the same for every row".to_owned())
        }
        Type::Reference => match reference() {
            None => Some(
                "is a `reference` to a model that is no entity, or that has no required `string` \
                 field to name a row by"
                    .to_owned(),
            ),
            Some(reference) if reference.owner.is_some() && spec.owner.is_none() => Some(format!(
                "is a `{}`, whose rows are their owners', and these are everyone's",
                reference.model
            )),
            Some(_) => None,
        },
        _ => Some(format!(
            "is a `{}`; a group is an `enum`, a `bool`, a `string`, a `reference`, or a \
             `month:<date>`",
            field.ty.name()
        )),
    }
}

/// What in the `panels` of the page whose regions hold `placed` is refused
/// whatever the app has, one line each.
pub(crate) fn own_problems<'spec>(
    panels: &[Panel],
    placed: impl Iterator<Item = &'spec Block>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, panel) in panels.iter().enumerate() {
        let said = panel.own_problems().into_iter();
        out.extend(said.map(|line| format!("the panel `{}`: {line}", panel.name)));
        if panels
            .iter()
            .take(nth)
            .any(|earlier| earlier.name == panel.name)
        {
            out.push(format!("two panels are called `{}`", panel.name));
        }
    }
    if panels.is_empty() {
        return out;
    }
    let mut drawn = Vec::new();
    collect(placed, &mut drawn);
    for panel in panels.iter().filter(|panel| !drawn.contains(&panel.name)) {
        out.push(format!(
            "no region draws the panel `{0}`: put a `Panel` in one, with `props = {{ panel = {{ from \
             = \"{PANELS}{0}\" }} }}`",
            panel.name
        ));
    }
    for name in drawn
        .iter()
        .filter(|name| !panels.iter().any(|panel| panel.name == **name))
    {
        out.push(format!(
            "a region draws the panel `{name}`, and no `[[panels]]` is called so"
        ));
    }
    out
}

/// Adds to `out` the name of each panel that `blocks`, or what they hold, draw.
fn collect<'spec>(blocks: impl Iterator<Item = &'spec Block>, out: &mut Vec<String>) {
    for block in blocks {
        let from = block
            .props
            .get("panel")
            .and_then(|panel| panel.get("from"))
            .and_then(Value::as_str)
            .and_then(|from| from.strip_prefix(PANELS));
        out.extend(
            from.map(str::to_owned)
                .filter(|_| block.component == COMPONENT),
        );
        collect(block.holds.iter(), out);
    }
}

/// What in `panels`, on a page for `access`, is refused in an app with the
/// entities `all` and the `roles`, one line each.
pub(crate) fn problems(
    panels: &[Panel],
    access: &Access,
    all: &[Listed<'_>],
    roles: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    for panel in panels {
        let Some((path, spec)) = all.iter().find(|(_, spec)| spec.name == panel.entity) else {
            out.push(format!(
                "the panel `{}`: the app has no entity `{1}`; `ignibyte make:entity {1} …` makes one",
                panel.name, panel.entity
            ));
            continue;
        };
        let said = panel.misfits(path, spec, access, all).into_iter();
        out.extend(said.map(|line| format!("the panel `{}`: {line}", panel.name)));
        out.extend(crud::strangers(path, spec, roles));
    }
    out
}

/// What a page begins with: the form of its range when a panel counts one, its
/// numbers side by side, then its charts.
pub(crate) fn begun(panels: &[Panel]) -> Vec<Block> {
    let (numbers, charts): (Vec<&Panel>, Vec<&Panel>) = panels
        .iter()
        .partition(|panel| panel.look() == Look::Number);
    let mut out = Vec::new();
    if panels.iter().any(|panel| panel.range().is_some()) {
        let from = compose::from(&format!("{PANELS}range"));
        out.push(Block::new(RANGE_FORM, vec![("range", from)]));
    }
    for (all, most) in [(numbers, 4), (charts, 2)] {
        let columns = all.len().min(most);
        let drawn: Vec<Block> = all
            .iter()
            .map(|panel| {
                let from = compose::from(&format!("{PANELS}{}", panel.name));
                Block::new(COMPONENT, vec![("panel", from)])
            })
            .collect();
        match i64::try_from(columns) {
            Ok(columns @ 2..) => {
                let props = vec![("columns", Value::Integer(columns))];
                out.push(Block::new("Grid", props).holding(drawn));
            }
            _ => out.extend(drawn),
        }
    }
    out
}

/// The entities the live ones of `panels` read.
pub(crate) fn live(panels: &[Panel]) -> Vec<String> {
    panels
        .iter()
        .filter(|panel| panel.live)
        .map(|panel| panel.entity.clone())
        .collect()
}

/// The tables of `panels`, as a command writes them.
pub(crate) fn text(panels: &[Panel]) -> String {
    panels.iter().map(Panel::text).collect()
}

/// Whether one of `panels` counts the rows of who opens its page alone, among the
/// entities `all`.
pub(crate) fn is_owned(panels: &[Panel], all: &[Listed<'_>]) -> bool {
    panels.iter().any(|panel| {
        all.iter()
            .any(|(_, spec)| spec.name == panel.entity && spec.owner.is_some())
    })
}

/// The names of `panels`, in their order.
pub(crate) fn names(panels: &[Panel]) -> Vec<String> {
    panels.iter().map(|panel| panel.name.clone()).collect()
}

/// What the templates are given for the `panels` of `page`; none when there are
/// none, or one names what is not among `all`.
pub(crate) fn view<'page>(
    panels: &[Panel],
    page: &'page Page,
    all: &[Listed<'_>],
    exports: Vec<Offered>,
) -> Option<View<'page>> {
    if panels.is_empty() {
        return None;
    }
    let mut shown = Vec::new();
    let mut models = Vec::new();
    for panel in panels {
        let (_, spec) = all.iter().find(|(_, spec)| spec.name == panel.entity)?;
        models.push(spec.name.clone());
        models.extend(
            panel
                .kept()
                .map(|(field, _)| entity::enum_name(spec, field)),
        );
        let one = panel.view(spec, all)?;
        models.extend(
            one.reference
                .as_ref()
                .map(|reference| reference.model.clone()),
        );
        models.extend(one.through.as_ref().map(|through| through.model.clone()));
        shown.push(one);
    }
    let owned = shown.iter().any(|one| one.owned.is_some());
    let live = shown.iter().any(|one| one.live);
    let ranged = shown.iter().any(|one| one.ranged.is_some());
    if owned {
        models.push("User".to_owned());
    }
    models.sort();
    models.dedup();
    let mut names: Vec<&str> = vec!["Asked", "Panels", "Shown"];
    if ranged {
        names.push("Range");
    }
    names.extend(shown.iter().map(|one| one.read));
    if shown
        .iter()
        .any(|one| one.read == "Span" && one.until.is_none())
    {
        names.push("Since");
    }
    if shown.iter().any(|one| one.read == "Referred") {
        names.push("Began");
    }
    names.sort_unstable();
    names.dedup();
    let is_grouped = |one: &&Shown| one.read == "Grouped";
    let is_named = shown
        .iter()
        .filter(is_grouped)
        .any(|one| one.reference.is_some());
    let std: Vec<String> = is_named
        .then(|| "use std::collections::BTreeMap;".to_owned())
        .into_iter()
        .collect();
    let mut uses = Vec::new();
    if shown.iter().any(|one| one.rust == "Decimal") {
        uses.push("use laravel::numeric::Decimal;".to_owned());
    }
    Some(View {
        page,
        panels: shown,
        owned,
        live,
        ranged,
        std,
        uses,
        shown: names.join(", "),
        models: match models.as_slice() {
            [model] => model.clone(),
            models => format!("{{{}}}", models.join(", ")),
        },
        exports,
    })
}
