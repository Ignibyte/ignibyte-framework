//! An entity's spec, `entities/<name>.entity.toml`: the one declaration of
//! a table. This module parses it, refuses what cannot be a model or a
//! table, and writes it back in its canonical form, which is also the
//! snapshot's.

use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Write as _;

use ignibyte_views::icons;
use serde::Deserialize;

use crate::clock;
use crate::entity::file;
use crate::entity::guard::Guard;
use crate::entity::public::Public;
use crate::entity::referred::Referred;
use crate::entity::rule::Counter;
use crate::entity::rule::Limit;
use crate::entity::rule::Offer;
use crate::entity::rule::Setter;
use crate::entity::rule::When;
use crate::list::List;
use crate::role::Access;
use crate::rules;

/// The columns every entity has, which no field may be named.
const IMPLIED: [&str; 3] = ["id", "created_at", "updated_at"];

/// The longest identifier PostgreSQL keeps whole.
pub(crate) const MAX_IDENTIFIER: usize = 63;

/// The longest `varchar` PostgreSQL has.
const MAX_STRING: u32 = 10_485_760;

/// The most digits Laravel Rust's schema builder takes, as a `u8`.
const MAX_PRECISION: u32 = 255;

/// A `string`'s longest length when its spec gives none.
pub(crate) const STRING_MAX: u32 = 255;

/// Whether a list has an entry in the nav when its spec does not say.
const fn shown() -> bool {
    true
}

/// One entity: a model and its table.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spec {
    /// The model's name, in Pascal case.
    pub(crate) name: String,
    /// The table.
    pub(crate) table: String,
    /// One line saying what the entity is.
    pub(crate) about: Option<String>,
    /// The field naming the user each row belongs to, a required reference.
    pub(crate) owner: Option<String>,
    /// Who may do what with its rows, when they are the business's and not
    /// each a user's.
    pub(crate) access: Option<Shared>,
    /// The list of its crud, when it says more than its fields do.
    pub(crate) list: Option<List>,
    /// The icon of its list's entry in the nav.
    pub(crate) icon: Option<String>,
    /// The group of the nav that entry stands in.
    pub(crate) group: Option<String>,
    /// Whether its list has an entry in the nav: an entity that a page of its own
    /// lists may do without.
    #[serde(default = "shown")]
    pub(crate) nav: bool,
    /// Whether its crud has a form for a new row: an entity whose rows come from
    /// elsewhere, such as an action, may do without.
    #[serde(default = "shown")]
    pub(crate) create: bool,
    /// The command of the app's that makes a row of an entity no form makes,
    /// for the audit to open a page on.
    pub(crate) example: Option<String>,
    /// The fields, in the spec's order.
    #[serde(deserialize_with = "fields")]
    pub(crate) fields: Vec<(String, Field)>,
    /// The indexes.
    #[serde(default, rename = "index")]
    pub(crate) indexes: Vec<Index>,
    /// The rows that are kept as they are.
    #[serde(default, rename = "guard")]
    pub(crate) guards: Vec<Guard>,
    /// The rows of other entities that name a row of it, which its crud's page
    /// of the row lists.
    #[serde(default)]
    pub(crate) referred: Vec<Referred>,
    /// What of it anyone may see, signed in or not; nothing when left out.
    pub(crate) public: Option<Public>,
    /// Whether it has one row alone, such as the business's settings, which
    /// its migration writes and which is never created or deleted.
    #[serde(default)]
    pub(crate) single: bool,
}

/// Who may do what with rows that are no one's own.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shared {
    /// Who may open the list and a row.
    pub(crate) read: Access,
    /// Who may create a row and edit one.
    pub(crate) write: Access,
    /// Who may delete one.
    pub(crate) delete: Access,
}

impl Shared {
    /// Each thing that may be done, by its key in a spec, with who may.
    pub(crate) const fn all(&self) -> [(&'static str, &Access); 3] {
        [
            ("read", &self.read),
            ("write", &self.write),
            ("delete", &self.delete),
        ]
    }

    /// Why it cannot be, one line each, whatever roles the app has, in an
    /// entity whose owner is `owner`.
    fn problems(&self, owner: Option<&str>) -> Vec<String> {
        let mut out = Vec::new();
        if owner.is_some() {
            out.push(
                "it has an `owner` and an `[access]`: its rows are each a user's own, or \
                 everybody's by role; keep one"
                    .to_owned(),
            );
        }
        for (key, access) in self.all() {
            if *access == Access::Anyone {
                out.push(format!(
                    "`access.{key}` is `\"anyone\"`, and a crud's pages are for who is signed in; \
                     `ignibyte make:list` makes a page anyone may open"
                ));
            } else if !access.is_within(&self.read) {
                out.push(format!(
                    "`access.{key}` is {access}, and `access.read` is {}: who may {key} a row may \
                     read it, since that is the page they come from and go to",
                    self.read
                ));
            }
        }
        out
    }
}

/// One field of an entity.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Field {
    /// The field's type.
    #[serde(rename = "type")]
    pub(crate) ty: Type,
    /// The least a number may be.
    pub(crate) min: Option<Limit>,
    /// The most a number may be, or a `string`'s longest length, which is 255
    /// when left out.
    pub(crate) max: Option<Limit>,
    /// The pattern the whole of a text matches.
    pub(crate) pattern: Option<String>,
    /// Whether a text is kept in lower case.
    #[serde(default)]
    pub(crate) lower: bool,
    /// Whether a `string` is an email address.
    #[serde(default)]
    pub(crate) email: bool,
    /// How a reference's control offers the rows it may name: `search`, those whose
    /// name holds what is typed; all of them when none.
    pub(crate) choices: Option<Offer>,
    /// When it is needed, for one that may be left out.
    pub(crate) required_if: Option<When>,
    /// The check of the app's that a text is held to.
    pub(crate) check: Option<String>,
    /// Who sets it, when no form does.
    pub(crate) set_by: Option<Setter>,
    /// Who may see it, of those who may read the row; all of them when left
    /// out.
    pub(crate) read: Option<Access>,
    /// Who may add and remove a file of it, of those who may write the row; all
    /// of them when left out. A file's alone.
    pub(crate) write: Option<Access>,
    /// What it is called, when its name in words is not that.
    pub(crate) label: Option<String>,
    /// What each value of an `enum` is called, when its own words are not that.
    pub(crate) labels: Option<BTreeMap<String, String>>,
    /// The currency of a number, by its code: `USD`.
    pub(crate) currency: Option<String>,
    /// The unit of a number: `mi`.
    pub(crate) unit: Option<String>,
    /// The numbers the database gives it.
    pub(crate) counter: Option<Counter>,
    /// A `decimal`'s digits.
    pub(crate) precision: Option<u32>,
    /// A `decimal`'s digits after the point.
    pub(crate) scale: Option<u32>,
    /// An `enum`'s values.
    pub(crate) values: Option<Vec<String>>,
    /// The model a `reference` points at.
    pub(crate) to: Option<String>,
    /// What a `reference` does when its target row is deleted.
    pub(crate) on_delete: Option<OnDelete>,
    /// Whether the column allows NULL.
    #[serde(default)]
    pub(crate) optional: bool,
    /// The column's default.
    pub(crate) default: Option<toml::Value>,
    /// What the audit gives it when it makes a row: a value that fits its
    /// type when left out.
    pub(crate) example: Option<Example>,
    /// The kinds a `file` or `files` may be: `jpg`, `png`, `pdf`.
    pub(crate) kinds: Option<Vec<String>>,
    /// The largest a file may be: `8mb`, `500kb`.
    pub(crate) largest: Option<String>,
    /// How many files a `files` holds.
    pub(crate) most: Option<u32>,
}

/// What the audit gives a field's control.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(
    untagged,
    expecting = "an `example` is text, a whole number, `true` or `false`; write a decimal, a date, a time or a moment as text"
)]
pub(crate) enum Example {
    /// Text, as it is typed.
    Text(String),
    /// A whole number.
    Number(i64),
    /// Whether a box is ticked.
    Flag(bool),
}

impl fmt::Display for Example {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Number(number) => write!(f, "{number}"),
            Self::Flag(flag) => write!(f, "{flag}"),
        }
    }
}

/// A field's type.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Type {
    /// Text of a bounded length.
    String,
    /// Long text.
    Text,
    /// A 32-bit integer.
    Int,
    /// A 64-bit integer.
    Bigint,
    /// An exact decimal.
    Decimal,
    /// A boolean.
    Bool,
    /// A calendar date.
    Date,
    /// A time of day to the minute, of no date and no zone.
    Time,
    /// A moment in time.
    Datetime,
    /// One of a list of values.
    Enum,
    /// The key of another model's row.
    Reference,
    /// A JSON document.
    Json,
    /// One file, kept on the disk.
    File,
    /// A set of files, kept on the disk.
    Files,
}

impl Type {
    /// The type's name in a spec.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Text => "text",
            Self::Int => "int",
            Self::Bigint => "bigint",
            Self::Decimal => "decimal",
            Self::Bool => "bool",
            Self::Date => "date",
            Self::Time => "time",
            Self::Datetime => "datetime",
            Self::Enum => "enum",
            Self::Reference => "reference",
            Self::Json => "json",
            Self::File => "file",
            Self::Files => "files",
        }
    }

    /// The type named `name`.
    fn named(name: &str) -> Option<Self> {
        const ALL: [Type; 14] = [
            Type::String,
            Type::Text,
            Type::Int,
            Type::Bigint,
            Type::Decimal,
            Type::Bool,
            Type::Date,
            Type::Time,
            Type::Datetime,
            Type::Enum,
            Type::Reference,
            Type::Json,
            Type::File,
            Type::Files,
        ];
        ALL.into_iter().find(|ty| ty.name() == name)
    }
}

/// What a reference does when the row it points at is deleted.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OnDelete {
    /// Refuse the delete.
    Restrict,
    /// Delete this row too.
    Cascade,
    /// Set the reference to NULL.
    SetNull,
}

impl OnDelete {
    /// The value's name in a spec.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Restrict => "restrict",
            Self::Cascade => "cascade",
            Self::SetNull => "set_null",
        }
    }
}

/// One index of an entity.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Index {
    /// The fields it covers, in order.
    pub(crate) fields: Vec<String>,
    /// Whether it refuses two rows with the same values.
    #[serde(default)]
    pub(crate) unique: bool,
}

/// Reads `[fields]` in the order the spec writes it.
pub(crate) fn fields<'de, D>(deserializer: D) -> Result<Vec<(String, Field)>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;

    let table = toml::Table::deserialize(deserializer)?;
    table
        .into_iter()
        .map(|(name, value)| {
            let field = value
                .try_into()
                .map_err(|error| D::Error::custom(format!("field `{name}`: {error}")))?;
            Ok((name, field))
        })
        .collect()
}

impl Field {
    /// A field of type `ty` with nothing else set.
    const fn of(ty: Type) -> Self {
        Self {
            ty,
            min: None,
            max: None,
            pattern: None,
            lower: false,
            email: false,
            choices: None,
            required_if: None,
            check: None,
            set_by: None,
            read: None,
            write: None,
            label: None,
            labels: None,
            currency: None,
            unit: None,
            counter: None,
            precision: None,
            scale: None,
            values: None,
            to: None,
            on_delete: None,
            optional: false,
            default: None,
            example: None,
            kinds: None,
            largest: None,
            most: None,
        }
    }

    /// Whether its column is that of `other`: an example is no part of one,
    /// nor is a rule, which a form holds and the column does not.
    pub(crate) fn is_column_of(&self, other: &Self) -> bool {
        let bare = |field: &Self| Self {
            example: None,
            kinds: None,
            largest: None,
            most: None,
            min: None,
            max: field.max.clone().filter(|_| field.ty == Type::String),
            pattern: None,
            lower: false,
            email: false,
            choices: None,
            required_if: None,
            check: None,
            set_by: None,
            read: None,
            write: None,
            label: None,
            labels: None,
            currency: None,
            unit: None,
            counter: field.counter.clone().map(|counter| Counter {
                by: None,
                ..counter
            }),
            ..field.clone()
        };
        bare(self) == bare(other)
    }

    /// Whether its rows are numbered as those of `other` are.
    pub(crate) fn has_counter_of(&self, other: &Self) -> bool {
        let shown = |field: &Self| {
            let counter = field.counter.as_ref();
            counter.map(|one| (one.from, one.prefix.clone(), one.digits))
        };
        shown(self) == shown(other)
    }

    /// The column that holds the field named `name`: `<name>_id` for a
    /// reference.
    pub(crate) fn column(&self, name: &str) -> String {
        match self.ty {
            Type::Reference => format!("{name}_id"),
            _ => name.to_owned(),
        }
    }

    /// A `string`'s longest length.
    pub(crate) fn longest(&self) -> u32 {
        match &self.max {
            Some(Limit::Number(max)) => u32::try_from(*max).unwrap_or(0),
            Some(Limit::Text(_)) | None => STRING_MAX,
        }
    }

    /// What a reference does on delete: `restrict` when left out.
    pub(crate) fn on_delete(&self) -> OnDelete {
        self.on_delete.unwrap_or(OnDelete::Restrict)
    }
}

impl Spec {
    /// The spec's file stem: the name in snake case.
    pub(crate) fn file(&self) -> String {
        rules::snake(&self.name)
    }

    /// The field named `name`.
    pub(crate) fn field(&self, name: &str) -> Option<&Field> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, field)| field)
    }

    /// The spec in `text`, read from `path`.
    ///
    /// # Errors
    ///
    /// One line for a spec that is not the format, or each of what
    /// [`Spec::problems`] finds, each starting with `path`.
    pub(crate) fn parse(path: &str, text: &str) -> Result<Self, Vec<String>> {
        let spec: Self =
            toml::from_str(text).map_err(|error| vec![format!("{path}: {}", error.message())])?;
        let spec = spec.explicit();
        let problems = spec.problems();
        if problems.is_empty() {
            Ok(spec)
        } else {
            Err(problems
                .into_iter()
                .map(|problem| format!("{path}: {problem}"))
                .collect())
        }
    }

    /// The spec with each reference's `on_delete` written out, as its
    /// snapshot has it: one left out is not a change.
    fn explicit(mut self) -> Self {
        for (_, field) in &mut self.fields {
            if field.ty == Type::Reference {
                field.on_delete = Some(field.on_delete());
            }
        }
        self
    }

    /// What of the spec's own text is refused, one line each.
    fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self
            .about
            .as_ref()
            .is_some_and(|about| about.chars().any(char::is_control))
        {
            out.push("`about` is more than one line".to_owned());
        }
        if self.example.as_ref().is_some_and(|command| {
            command.trim().is_empty() || command.chars().any(char::is_control)
        }) {
            out.push("`example` is no command of the app's, on one line".to_owned());
        }
        out
    }

    /// What in the spec cannot be a model or a table, one line each.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !rules::is_pascal(&self.name) {
            out.push(format!(
                "`name` is `{}`, which is not Pascal case, such as `Note`",
                self.name
            ));
        }
        if rules::is_keyword(&self.file()) {
            out.push(format!(
                "`name` is `{}`, whose module `{}` is a Rust keyword",
                self.name,
                self.file()
            ));
        }
        if rules::is_laravel_table(&self.table) {
            out.push(format!(
                "`table` is `{}`, which Laravel's own migrations make",
                self.table
            ));
        }
        if rules::is_sends_table(&self.table) {
            out.push(format!(
                "`table` is `{}`, a name that the `crud` recipe keeps for the forms that were \
                 sent: `{}`, or one that ends with `_{}`",
                self.table,
                rules::SENDS,
                rules::SENDS
            ));
        }
        if !rules::is_snake(&self.table) || self.table.len() > MAX_IDENTIFIER {
            out.push(format!(
                "`table` is `{}`, which is not a snake case name of at most {MAX_IDENTIFIER} \
                 characters",
                self.table
            ));
        }
        out.extend(self.lines());
        out.extend(nav_problems(self.icon.as_deref(), self.group.as_deref()));
        if self.fields.is_empty() {
            out.push("it has no field".to_owned());
        }
        for (at, (name, field)) in self.fields.iter().enumerate() {
            let column = field.column(name);
            let earlier = self.fields.iter().take(at);
            if let Some((other, _)) = earlier
                .rev()
                .find(|(other, field)| field.column(other) == column)
            {
                out.push(if other == name {
                    format!("field `{name}` is given twice")
                } else {
                    format!("field `{name}` has the column `{column}`, which is field `{other}`'s")
                });
            }
        }
        for (name, field) in &self.fields {
            out.extend(
                self.field_problems(name, field)
                    .into_iter()
                    .map(|problem| format!("field `{name}` {problem}")),
            );
        }
        if let Some(owner) = &self.owner {
            let owns = self
                .field(owner)
                .is_some_and(|field| field.ty == Type::Reference && !field.optional);
            if !owns {
                out.push(format!(
                    "`owner` is `{owner}`, which is not a required reference field"
                ));
            }
        }
        if let Some(shared) = &self.access {
            out.extend(shared.problems(self.owner.as_deref()));
        }
        for (name, field) in &self.fields {
            let problems = field.read.iter().flat_map(|read| self.unseen(name, read));
            out.extend(problems.map(|problem| format!("field `{name}` {problem}")));
            let problems = field
                .write
                .iter()
                .flat_map(|write| self.unwritten(field, write));
            out.extend(problems.map(|problem| format!("field `{name}` {problem}")));
        }
        out.extend(self.guards.iter().flat_map(|guard| guard.problems(self)));
        out.extend(self.public.iter().flat_map(|public| public.problems(self)));
        out.extend(self.index_problems());
        if self.single {
            out.extend(self.single_problems());
        }
        out
    }

    /// Why it cannot have one row alone, one line each: the row is the
    /// business's, written by its migration with each field's default, and it is
    /// listed, created, deleted and shown to anyone by no page.
    fn single_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.owner.is_some() || self.access.is_none() {
            out.push(
                "`single` is for one row of the business's: it has an `[access]` and no `owner`"
                    .to_owned(),
            );
        }
        for (key, is_there) in [
            ("[list]", self.list.is_some()),
            ("[public]", self.public.is_some()),
        ] {
            if is_there {
                out.push(format!("`single` has no list, so no `{key}`"));
            }
        }
        for (name, field) in &self.fields {
            if !field.optional && field.default.is_none() && field.counter.is_none() {
                out.push(format!(
                    "field `{name}` is required with no `default`, and the one row is written \
                     before anyone sets it"
                ));
            }
            if file::is_files(field.ty) {
                out.push(format!(
                    "field `{name}` keeps files, which a row's own page adds, and `single` has \
                     none yet"
                ));
            }
        }
        out
    }

    /// What in its indexes cannot be, one line each.
    fn index_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (nth, index) in self.indexes.iter().enumerate() {
            let named = index.fields.join(", ");
            if index.fields.is_empty() {
                out.push("an index has no field".to_owned());
            }
            let mut earlier = self.indexes.iter().take(nth);
            if earlier.any(|other| other.fields == index.fields) {
                out.push(format!("two indexes are over `{named}`"));
            }
            let counted = index
                .fields
                .first()
                .and_then(|name| self.field(name))
                .is_some_and(|field| field.counter.is_some());
            if index.unique && index.fields.len() == 1 && counted {
                out.push(format!(
                    "a unique index is over `{named}`, a counter, which has one of its own"
                ));
            }
            for (at, name) in index.fields.iter().enumerate() {
                if index.fields.iter().take(at).any(|other| other == name) {
                    out.push(format!("an index names `{name}` twice"));
                }
                if self.field(name).is_some_and(|field| field.ty == Type::Json) {
                    out.push(format!(
                        "an index names `{name}`, a `json`, which PostgreSQL cannot order"
                    ));
                }
                if self
                    .field(name)
                    .is_some_and(|field| file::is_files(field.ty))
                {
                    out.push(format!(
                        "an index names `{name}`, which holds files, and no row is found by them"
                    ));
                }
            }
            let unknown = index
                .fields
                .iter()
                .filter(|field| self.field(field).is_none() && !IMPLIED.contains(&field.as_str()));
            out.extend(unknown.map(|field| format!("an index names `{field}`, which is no field")));
        }
        out
    }

    /// Who may read a row: any signed-in user, when its spec does not say.
    pub(crate) fn readers(&self) -> &Access {
        self.access
            .as_ref()
            .map_or(&Access::User, |shared| &shared.read)
    }

    /// Whether someone may write a row and not see the field `field` of it.
    pub(crate) fn is_written_unseen(&self, field: &Field) -> bool {
        let writers = self.access.as_ref().map(|shared| &shared.write);
        field
            .read
            .as_ref()
            .zip(writers)
            .is_some_and(|(read, writers)| !writers.is_within(read))
    }

    /// Why the files of `field` cannot be added and removed by `write` alone,
    /// each to follow ``field `<name>` ``.
    fn unwritten(&self, field: &Field, write: &Access) -> Vec<String> {
        let mut out = Vec::new();
        if !matches!(field.ty, Type::File | Type::Files) {
            out.push(
                "says who may `write` it, which is a file's: a field a form posts is written by \
                 who may write the row"
                    .to_owned(),
            );
        }
        let Some(shared) = &self.access else {
            out.push(
                "says who may `write` it, which is for an entity with an `[access]`: other rows \
                 are each written by their owner alone"
                    .to_owned(),
            );
            return out;
        };
        if !write.is_within(&shared.write) {
            out.push(format!(
                "has `write = {write}`, and `access.write` is {}: who may not write a row adds \
                 no file to it",
                shared.write
            ));
        }
        out
    }

    /// Why the field `name` cannot be for `read` alone, each to follow
    /// ``field `<name>` ``.
    fn unseen(&self, name: &str, read: &Access) -> Vec<String> {
        let Some(shared) = &self.access else {
            return vec![
                "says who may `read` it, which is for an entity with an `[access]`: other rows \
                 are each seen by their owner alone"
                    .to_owned(),
            ];
        };
        let mut out = Vec::new();
        if !read.is_within(&shared.read) {
            out.push(format!(
                "has `read = {read}`, and `access.read` is {}: who may not read a row sees no \
                 field of it",
                shared.read
            ));
        }
        let Some(field) = self
            .field(name)
            .filter(|field| field.is_posted() && self.is_written_unseen(field))
        else {
            return out;
        };
        if !field.optional {
            out.push(format!(
                "has `read = {read}` and is required, and `access.write` is {}: who may not see it \
                 could make no row; let it be `optional`, or let no one write a row who may not \
                 see all of it",
                shared.write
            ));
        }
        let is_unique = |index: &&Index| index.unique && index.fields.iter().any(|one| one == name);
        if self.indexes.iter().any(|index| is_unique(&index)) {
            out.push(format!(
                "has `read = {read}` and is in a unique index, and `access.write` is {}: the \
                 refusal of a row would tell who may not see it what another row has",
                shared.write
            ));
        }
        out
    }

    /// What is wrong with one field, each to follow ``field `<name>` ``.
    fn field_problems(&self, name: &str, field: &Field) -> Vec<String> {
        let mut out = Vec::new();
        let file = self.file();
        if !rules::is_snake(name) || field.column(name).len() > MAX_IDENTIFIER {
            out.push(format!(
                "is not a snake case name of at most {MAX_IDENTIFIER} characters"
            ));
        }
        if IMPLIED.contains(&name) {
            out.push(
                "is reserved: `id`, `created_at` and `updated_at` are every entity's own columns"
                    .to_owned(),
            );
        }
        if rules::is_keyword(name) {
            out.push(format!(
                "is a Rust keyword, which cannot name a model's field: give it another name, \
                 such as `{file}_{name}`"
            ));
        }
        if rules::is_model_method(name) {
            out.push(format!(
                "is a function `#[model]` generates, which cannot name a model's field: give \
                 it another name, such as `{file}_{name}`"
            ));
        }
        let column = field.column(name);
        if column != name && self.field(&column).is_some() {
            out.push(format!(
                "is held in the column `{column}`, which another field is named"
            ));
        }
        let ty = field.ty;
        let mut belongs = |given: bool, key: &str, owner: Type| {
            if given && ty != owner {
                out.push(format!(
                    "is a {}, and `{key}` belongs to a {}",
                    ty.name(),
                    owner.name()
                ));
            }
        };
        belongs(field.precision.is_some(), "precision", Type::Decimal);
        belongs(field.scale.is_some(), "scale", Type::Decimal);
        belongs(field.values.is_some(), "values", Type::Enum);
        belongs(field.to.is_some(), "to", Type::Reference);
        belongs(field.on_delete.is_some(), "on_delete", Type::Reference);
        out.extend(file::problems(field));
        out.extend(field.rule_problems());
        let needed = field.required_if.iter();
        out.extend(needed.flat_map(|when| when.problems(self, field)));
        out.extend(field.shown_problems());
        if let Some(by) = field.counter.as_ref().and_then(|one| one.by.as_ref())
            && !IMPLIED.contains(&by.as_str())
            && self
                .field(by)
                .is_none_or(|of| of.ty == Type::Json || of.counter.is_some())
        {
            out.push(format!(
                "has a `counter` in the order of `{by}`, which is no field to order by"
            ));
        }
        match ty {
            Type::String if !(1..=MAX_STRING).contains(&field.longest()) => {
                out.push(format!(
                    "has `max = {}`, which is not 1 to {MAX_STRING}",
                    field.longest()
                ));
            }
            Type::Decimal => match (field.precision, field.scale) {
                (Some(precision), Some(scale))
                    if (1..=MAX_PRECISION).contains(&precision) && scale <= precision => {}
                _ => out.push(format!(
                    "is a decimal, which needs `precision` of 1 to {MAX_PRECISION} and a `scale` \
                     no larger"
                )),
            },
            Type::Enum => out.extend(value_problems(field.values.as_deref().unwrap_or_default())),
            Type::Reference => {
                match &field.to {
                    Some(to) if rules::is_pascal(to) => {}
                    _ => out.push(
                        "is a reference, which needs `to`, a model's name such as `User`"
                            .to_owned(),
                    ),
                }
                if field.on_delete() == OnDelete::SetNull && !field.optional {
                    out.push(
                        "has `on_delete = \"set_null\"`, which needs `optional = true`".to_owned(),
                    );
                }
            }
            _ => {}
        }
        if let Some(default) = &field.default {
            out.extend(default_problem(field, default));
        }
        out
    }

    /// The spec's canonical text, the same for any spelling of one spec:
    /// what `make:entity` writes, and under its header, the snapshot.
    pub(crate) fn text(&self) -> String {
        let mut out = format!(
            "name = {}\ntable = {}\n",
            quote(&self.name),
            quote(&self.table)
        );
        if let Some(about) = &self.about {
            out.push_str(&format!("about = {}\n", quote(about)));
        }
        if let Some(owner) = &self.owner {
            out.push_str(&format!("owner = {}\n", quote(owner)));
        }
        for (key, value) in [
            ("icon", &self.icon),
            ("group", &self.group),
            ("example", &self.example),
        ] {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {}\n", quote(value)));
            }
        }
        if !self.nav {
            out.push_str("nav = false\n");
        }
        if !self.create {
            out.push_str("create = false\n");
        }
        if self.single {
            out.push_str("single = true\n");
        }
        if let Some(shared) = &self.access {
            out.push_str("\n[access]\n");
            for (key, access) in shared.all() {
                out.push_str(&format!("{key} = {access}\n"));
            }
        }
        out.push_str("\n[fields]\n");
        out.push_str(&fields_text(&self.fields));
        for index in &self.indexes {
            let _ = write!(
                out,
                "\n[[index]]\nfields = {}\nunique = {}\n",
                list(&index.fields),
                index.unique
            );
        }
        for guard in &self.guards {
            out.push_str(&guard.text());
        }
        for referred in &self.referred {
            out.push_str(&referred.text());
        }
        if let Some(public) = &self.public {
            out.push_str(&public.text());
        }
        if let Some(list) = &self.list {
            out.push_str(&list.text("list"));
        }
        out
    }

    /// `fields` as those of an entity named `name`, which is none: a form's, whose
    /// rules for a field are an entity's too.
    pub(crate) fn of_fields(name: &str, fields: Vec<(String, Field)>) -> Self {
        Self {
            name: name.to_owned(),
            table: "forms".to_owned(),
            about: None,
            owner: None,
            access: None,
            list: None,
            icon: None,
            group: None,
            nav: true,
            create: true,
            example: None,
            fields,
            guards: Vec::new(),
            referred: Vec::new(),
            public: None,
            single: false,
            indexes: Vec::new(),
        }
    }

    /// The spec `make:entity`'s arguments describe.
    ///
    /// # Errors
    ///
    /// One line for each argument that is not its form, and each of what
    /// [`Spec::problems`] finds.
    pub(crate) fn from_arguments(arguments: &Arguments<'_>) -> Result<Self, Vec<String>> {
        let (fields, mut problems) = field_lines(arguments.fields);
        let given = arguments.indexes.iter().chain(arguments.uniques);
        let starts: Vec<&str> = given
            .filter_map(|fields| fields.split(',').next())
            .collect();
        // PostgreSQL indexes no reference by itself: the owner's is read
        // newest first by every list, and the others on each delete.
        let references = fields
            .iter()
            .filter(|(name, field)| field.ty == Type::Reference && !starts.contains(&name.as_str()))
            .map(|(name, _)| {
                if arguments.owner == Some(name.as_str()) {
                    format!("{name},created_at")
                } else {
                    name.clone()
                }
            })
            .collect::<Vec<String>>();
        let index = |fields: &String, unique| Index {
            fields: fields.split(',').map(str::to_owned).collect(),
            unique,
        };
        let spec = Self {
            name: arguments.name.to_owned(),
            table: arguments.table.map_or_else(
                || rules::plural(&rules::snake(arguments.name)),
                str::to_owned,
            ),
            about: arguments.about.map(str::to_owned),
            owner: arguments.owner.map(str::to_owned),
            access: arguments.access.clone(),
            list: None,
            icon: arguments.icon.map(str::to_owned),
            group: arguments.group.map(str::to_owned),
            nav: true,
            create: true,
            example: None,
            fields,
            guards: Vec::new(),
            referred: Vec::new(),
            public: None,
            single: arguments.single,
            indexes: arguments
                .indexes
                .iter()
                .chain(&references)
                .map(|fields| index(fields, false))
                .chain(arguments.uniques.iter().map(|fields| index(fields, true)))
                .collect(),
        }
        .explicit();
        problems.extend(spec.problems());
        if problems.is_empty() {
            Ok(spec)
        } else {
            Err(problems)
        }
    }
}

/// `make:entity`'s arguments, as given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The model's name.
    pub(crate) name: &'given str,
    /// Each `--field`.
    pub(crate) fields: &'given [String],
    /// Each `--index`.
    pub(crate) indexes: &'given [String],
    /// Each `--unique`.
    pub(crate) uniques: &'given [String],
    /// `--table`.
    pub(crate) table: Option<&'given str>,
    /// `--owner`.
    pub(crate) owner: Option<&'given str>,
    /// `--read`, `--write` and `--delete`.
    pub(crate) access: Option<Shared>,
    /// `--about`.
    pub(crate) about: Option<&'given str>,
    /// `--icon`.
    pub(crate) icon: Option<&'given str>,
    /// `--group`.
    pub(crate) group: Option<&'given str>,
    /// `--single`.
    pub(crate) single: bool,
}

/// The fields the `--field` `lines` describe, and one line for each that is
/// not its form.
pub(crate) fn field_lines(lines: &[String]) -> (Vec<(String, Field)>, Vec<String>) {
    let mut fields = Vec::new();
    let mut problems = Vec::new();
    for line in lines {
        match field_line(line) {
            Ok(field) => fields.push(field),
            Err(problem) => problems.push(format!("--field {line}: {problem}")),
        }
    }
    (fields, problems)
}

/// The words of a `--field` line, parted by each `:` outside brackets, so that
/// a label may hold one: `opens:string:label(Time, 09:00 to 18:00)`.
fn words(line: &str) -> Vec<&str> {
    let (mut out, mut start, mut depth) = (Vec::new(), 0, 0_usize);
    for (at, letter) in line.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                out.push(line.get(start..at).unwrap_or_default());
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(line.get(start..).unwrap_or_default());
    out
}

/// The field a `--field` line describes:
/// `<name>:<type>[:<arg>][:<rule>]…[:optional][=<default>]`.
fn field_line(line: &str) -> Result<(String, Field), String> {
    let (line, default) = match line.split_once('=') {
        Some((line, default)) => (line, Some(default)),
        None => (line, None),
    };
    let mut parts = words(line);
    let mut said = Field::of(Type::Text);
    while let Some(word) = parts.last().filter(|_| parts.len() > 2) {
        if !said.say(word)? {
            break;
        }
        parts.pop();
    }
    let (name, ty, argument) = match parts.as_slice() {
        [name, ty] => (*name, *ty, None),
        [name, ty, argument] => (*name, *ty, Some(*argument)),
        _ => {
            return Err(
                "it is not `<name>:<type>[:<arg>][:<rule>]…[:optional][=<default>]`".to_owned(),
            );
        }
    };
    let ty = Type::named(ty).ok_or_else(|| format!("`{ty}` is not a field type"))?;
    let mut field = Field { ty, ..said };
    let number = |text: &str| {
        text.parse::<u32>()
            .map_err(|_| format!("`{text}` is not a whole number"))
    };
    match (ty, argument) {
        (_, None) => {}
        (Type::String, Some(max)) if field.max.is_none() => {
            field.max = Some(Limit::Number(number(max)?.into()));
        }
        (Type::Decimal, Some(digits)) => {
            let (precision, scale) = digits
                .split_once(',')
                .ok_or_else(|| "a decimal's argument is `<precision>,<scale>`".to_owned())?;
            field.precision = Some(number(precision)?);
            field.scale = Some(number(scale)?);
        }
        (Type::Enum, Some(values)) => {
            field.values = Some(values.split(',').map(str::to_owned).collect());
        }
        (Type::File | Type::Files, Some(kinds)) => {
            field.kinds = Some(kinds.split(',').map(str::to_owned).collect());
        }
        (Type::Reference, Some(target)) => {
            let (to, on_delete) = match target.split_once(',') {
                Some((to, on_delete)) => (to, Some(on_delete)),
                None => (target, None),
            };
            field.to = Some(to.to_owned());
            field.on_delete = match on_delete {
                None => None,
                Some("restrict") => Some(OnDelete::Restrict),
                Some("cascade") => Some(OnDelete::Cascade),
                Some("set_null") => Some(OnDelete::SetNull),
                Some(other) => {
                    return Err(format!(
                        "`{other}` is not `restrict`, `cascade` or `set_null`"
                    ));
                }
            };
        }
        (_, Some(argument)) => {
            return Err(format!(
                "a {} takes no argument, and `{argument}` is given",
                ty.name()
            ));
        }
    }
    field.default = match (ty, default) {
        (_, None) => None,
        (Type::Bool, Some("true")) => Some(toml::Value::Boolean(true)),
        (Type::Bool, Some("false")) => Some(toml::Value::Boolean(false)),
        (Type::Int | Type::Bigint, Some(text)) => {
            Some(toml::Value::Integer(text.parse().map_err(|_| {
                format!("the default `{text}` is not a whole number")
            })?))
        }
        (_, Some(text)) => Some(toml::Value::String(text.to_owned())),
    };
    Ok((name.to_owned(), field))
}

/// What is wrong with an enum's values, each to follow ``field `<name>` ``.
fn value_problems(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if values.is_empty() {
        out.push("is an enum, which needs `values`".to_owned());
    }
    for (at, value) in values.iter().enumerate() {
        if !rules::is_snake(value) {
            out.push(format!(
                "has the value `{value}`, which is not a snake case name"
            ));
        }
        let variant = rules::pascal(value);
        if values
            .iter()
            .take(at)
            .any(|earlier| rules::pascal(earlier) == variant)
        {
            out.push(format!("has two values that are the variant `{variant}`"));
        }
    }
    out
}

/// What is wrong with a field's default, to follow ``field `<name>` ``.
fn default_problem(field: &Field, default: &toml::Value) -> Option<String> {
    let fits = match (field.ty, default) {
        (Type::String | Type::Text, toml::Value::String(text)) => {
            !text.chars().any(char::is_control)
                && (field.ty == Type::Text
                    || u32::try_from(text.chars().count())
                        .is_ok_and(|length| length <= field.longest()))
        }
        (Type::Enum, toml::Value::String(text)) => field
            .values
            .as_ref()
            .is_some_and(|values| values.contains(text)),
        (Type::Time, toml::Value::String(text)) => clock::read(text).is_some(),
        (Type::Int, toml::Value::Integer(number)) => i32::try_from(*number).is_ok(),
        (Type::Bigint, toml::Value::Integer(_)) | (Type::Bool, toml::Value::Boolean(_)) => true,
        _ => false,
    };
    (!fits).then(|| {
        format!(
            "has a `default` that a {} cannot take: a string, text or enum takes text (a \
             string, no longer than its `max`; an enum, one of its values), a time `HH:MM` as text, an int or bigint a whole number, a bool \
             `true` or `false`, and no other type a default",
            field.ty.name()
        )
    })
}

/// `fields` as the lines of a TOML table, the same for any spelling of them,
/// as the app's formatter lays them out: where a line is too long, each array
/// in it has an item a line.
pub(crate) fn fields_text(fields: &[(String, Field)]) -> String {
    let mut out = String::new();
    for (name, field) in fields {
        let line = field_text(name, field, list);
        if line.chars().count() <= rules::TS_WIDTH {
            out.push_str(&line);
        } else {
            out.push_str(&field_text(name, field, opened));
        }
        out.push('\n');
    }
    out
}

/// `items` as a TOML array of strings, an item a line.
fn opened(items: &[String]) -> String {
    let held: String = items
        .iter()
        .map(|item| format!("    {},\n", quote(item)))
        .collect();
    format!("[\n{held}]")
}

/// The field `name` as it is in a TOML table, with its arrays as `lay` writes
/// one.
fn field_text(name: &str, field: &Field, lay: fn(&[String]) -> String) -> String {
    let mut parts = vec![format!("type = {}", quote(field.ty.name()))];
    for (key, limit) in [("min", &field.min), ("max", &field.max)] {
        parts.extend(limit.as_ref().map(|limit| format!("{key} = {limit}")));
    }
    for (key, text) in [("pattern", &field.pattern), ("check", &field.check)] {
        parts.extend(text.as_ref().map(|text| format!("{key} = {}", quote(text))));
    }
    if field.lower {
        parts.push("lower = true".to_owned());
    }
    if field.email {
        parts.push("email = true".to_owned());
    }
    if field.searches() {
        parts.push("choices = \"search\"".to_owned());
    }
    let needed = field.required_if.as_ref();
    parts.extend(needed.map(|when| format!("required_if = {}", when.text(lay))));
    if field.set_by.is_some() {
        parts.push("set_by = \"app\"".to_owned());
    }
    for (key, access) in [("read", &field.read), ("write", &field.write)] {
        parts.extend(access.as_ref().map(|access| match access.roles() {
            [] => format!("{key} = {access}"),
            roles => format!("{key} = {}", lay(roles)),
        }));
    }
    for (key, text) in [
        ("label", &field.label),
        ("currency", &field.currency),
        ("unit", &field.unit),
    ] {
        parts.extend(text.as_ref().map(|text| format!("{key} = {}", quote(text))));
    }
    if let Some(labels) = field.labels.as_ref().filter(|labels| !labels.is_empty()) {
        let held: Vec<String> = labels
            .iter()
            .map(|(value, label)| format!("{value} = {}", quote(label)))
            .collect();
        parts.push(format!("labels = {{ {} }}", held.join(", ")));
    }
    if let Some(counter) = &field.counter {
        parts.push(format!("counter = {}", counter.text()));
    }
    if let Some(precision) = field.precision {
        parts.push(format!("precision = {precision}"));
    }
    if let Some(scale) = field.scale {
        parts.push(format!("scale = {scale}"));
    }
    if let Some(values) = &field.values {
        parts.push(format!("values = {}", lay(values)));
    }
    if let Some(kinds) = &field.kinds {
        parts.push(format!("kinds = {}", lay(kinds)));
    }
    if let Some(largest) = &field.largest {
        parts.push(format!("largest = {}", quote(largest)));
    }
    if let Some(most) = field.most {
        parts.push(format!("most = {most}"));
    }
    if let Some(to) = &field.to {
        parts.push(format!("to = {}", quote(to)));
        parts.push(format!("on_delete = {}", quote(field.on_delete().name())));
    }
    if field.optional {
        parts.push("optional = true".to_owned());
    }
    match &field.default {
        Some(toml::Value::String(text)) => parts.push(format!("default = {}", quote(text))),
        Some(toml::Value::Integer(number)) => parts.push(format!("default = {number}")),
        Some(toml::Value::Boolean(flag)) => parts.push(format!("default = {flag}")),
        _ => {}
    }
    match &field.example {
        Some(Example::Text(text)) => parts.push(format!("example = {}", quote(text))),
        Some(other) => parts.push(format!("example = {other}")),
        None => {}
    }
    format!("{name} = {{ {} }}", parts.join(", "))
}

/// `text` as a TOML basic string.
pub(crate) fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The line or lines of TOML giving `key` the array of `items`, as the
/// app's formatter lays them out: on one line where it fits.
pub(crate) fn array(key: &str, items: &[String]) -> String {
    let line = format!("{key} = {}", list(items));
    if items.is_empty() || line.chars().count() <= rules::TS_WIDTH {
        return format!("{line}\n");
    }
    let held: String = items
        .iter()
        .map(|item| format!("    {},\n", quote(item)))
        .collect();
    format!("{key} = [\n{held}]\n")
}

/// `items` as a TOML array of strings.
pub(crate) fn list(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| quote(item)).collect();
    format!("[{}]", quoted.join(", "))
}

/// Why an entry of the nav cannot have `icon` or stand in `group`, one line
/// each.
pub(crate) fn nav_problems(icon: Option<&str>, group: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    out.extend(
        icon.and_then(icons::refused)
            .map(|line| format!("`icon`: {line}")),
    );
    if let Some(group) = group.filter(|group| !rules::is_label(group)) {
        out.push(format!(
            "the group `{group}` is not one: letters, digits, spaces and `-`"
        ));
    }
    out
}
