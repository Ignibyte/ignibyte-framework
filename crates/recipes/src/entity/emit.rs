//! What an entity's spec becomes in Laravel Rust's terms: the schema
//! builder's statements and the model's fields. The templates lay these out;
//! they decide nothing.

use std::collections::BTreeMap;
use std::iter;

use rustal_wf::digest;
use serde::Serialize;

use crate::entity::diff::Change;
use crate::entity::file;
use crate::entity::rule::Counter;
use crate::entity::spec::{Field, Index, MAX_IDENTIFIER, OnDelete, Spec, Type};
use crate::rules;

/// How much of a hash tells one shortened name from another: 64 bits, as hexadecimal digits.
const GUARD_HASH: usize = 16;

/// The table of each model a reference may point at, by the model's name.
pub(crate) type Tables = BTreeMap<String, String>;

/// What the model's template is given.
#[derive(Debug, Serialize)]
pub(crate) struct Model {
    /// The spec's path, for the header.
    spec: String,
    /// The model's name.
    name: String,
    /// The table.
    table: String,
    /// One line saying what the entity is.
    about: Option<String>,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The `use` lines of this crate.
    crate_uses: Vec<String>,
    /// The enums the fields need.
    enums: Vec<Enumeration>,
    /// The columns between `id` and the timestamps.
    columns: Vec<Column>,
    /// The relationships.
    relations: Vec<Column>,
}

/// One enum a field needs.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Enumeration {
    /// The enum's name: the model's, then the field's.
    name: String,
    /// The field.
    field: String,
    /// The variants, with the value each is stored as.
    variants: Vec<Variant>,
}

/// One variant of an [`Enumeration`].
#[derive(Clone, Debug, Serialize)]
struct Variant {
    /// The variant.
    name: String,
    /// The value it is stored as.
    value: String,
}

/// One field of the model's struct.
#[derive(Debug, Serialize)]
struct Column {
    /// The attributes above it.
    attributes: Vec<String>,
    /// The field's name.
    name: String,
    /// The field's type.
    ty: String,
}

/// What a migration's template is given.
#[derive(Debug, Serialize)]
pub(crate) struct Migration {
    /// The spec's path, for the header.
    spec: String,
    /// The table.
    table: String,
    /// The blueprint's statements for the columns, or an alter's steps.
    statements: Vec<String>,
    /// The blueprint's statements for the indexes.
    indexes: Vec<String>,
    /// The counters it makes, each a sequence of the database's.
    counters: Vec<Numbered>,
    /// Whether a statement names SQL of its own, as a default of files does.
    raw: bool,
    /// Whether the table holds one row alone, which the create migration writes.
    single: bool,
}

impl Migration {
    /// It, saying whether one of its statements names SQL of its own.
    fn with_raw(self) -> Self {
        let raw = self
            .statements
            .iter()
            .any(|statement| statement.contains(RAW));
        Self { raw, ..self }
    }
}

/// What a statement says when it names SQL of its own.
const RAW: &str = "db::raw!";

/// A counter a migration makes.
#[derive(Debug, Serialize)]
struct Numbered {
    /// The statements before its column is there: the sequence.
    before: String,
    /// The statements after, for a table that has rows: each is given its
    /// number, and the sequence goes on from the last.
    fill: Vec<String>,
    /// The blueprint's statement that then asks a value of every row.
    settle: String,
    /// The statement that gives the sequence to its column, to go when the
    /// column does.
    after: String,
}

/// The counter of the field `name` of `spec`; none when it has none.
fn numbered(spec: &Spec, name: &str, field: &Field) -> Option<Numbered> {
    let counter = field.counter.as_ref()?;
    let (table, from) = (&spec.table, counter.from);
    let sequence = Counter::sequence(table, name);
    let order = match counter.by.as_deref() {
        Some(by) => {
            let by = spec
                .field(by)
                .map_or_else(|| by.to_owned(), |of| of.column(by));
            format!("{by}, id")
        }
        None => "id".to_owned(),
    };
    let shown = counter.shown(field.ty, "numbered.number");
    let fill = [
        format!(
            "UPDATE {table} SET {name} = {shown} FROM (SELECT id, {} + row_number() \
             OVER (ORDER BY {order}) AS number FROM {table}) AS numbered WHERE {table}.id = \
             numbered.id",
            from - 1
        ),
        format!("SELECT setval('{sequence}', {from} + count(*), false) FROM {table}"),
    ];
    Some(Numbered {
        before: literal(&format!("CREATE SEQUENCE {sequence} START WITH {from}")),
        fill: fill.iter().map(|sql| literal(sql)).collect(),
        settle: format!("{}.change()", column(spec, name, field, &Tables::new())),
        after: literal(&format!(
            "ALTER SEQUENCE {sequence} OWNED BY {table}.{name}"
        )),
    })
}

/// `sql` as the literal of one of Laravel's SQL macros, which read what is in
/// braces.
fn literal(sql: &str) -> String {
    format!("{:?}", sql.replace('{', "{{").replace('}', "}}"))
}

/// The name of the enum for `spec`'s field `field`.
pub(crate) fn enum_name(spec: &Spec, field: &str) -> String {
    format!("{}{}", spec.name, rules::pascal(field))
}

/// The enum `spec` needs for its field `name`, which is `field`.
pub(crate) fn enumeration(spec: &Spec, name: &str, field: &Field) -> Enumeration {
    Enumeration {
        name: enum_name(spec, name),
        field: name.to_owned(),
        variants: field
            .values
            .iter()
            .flatten()
            .map(|value| Variant {
                name: rules::pascal(value),
                value: value.clone(),
            })
            .collect(),
    }
}

/// The model of `spec`, read from `path`. A reference to a model the spec's
/// crate does not see (`seen`) is its column alone.
pub(crate) fn model(path: &str, spec: &Spec, seen: impl Fn(&str) -> bool) -> Model {
    let mut uses = vec!["use laravel::time::Timestamp;".to_owned()];
    let mut crate_uses = Vec::new();
    let mut enums = Vec::new();
    let mut columns = Vec::new();
    let mut relations = Vec::new();
    for (name, field) in &spec.fields {
        let base = match field.ty {
            Type::String | Type::Text => "String".to_owned(),
            Type::Int => "i32".to_owned(),
            Type::Bigint => "i64".to_owned(),
            Type::Bool => "bool".to_owned(),
            Type::Datetime => "Timestamp".to_owned(),
            Type::Json | Type::File | Type::Files => "serde_json::Value".to_owned(),
            Type::Reference => "u64".to_owned(),
            Type::Decimal => {
                uses.push("use laravel::numeric::Decimal;".to_owned());
                "Decimal".to_owned()
            }
            Type::Date => {
                uses.push("use laravel::time::civil::Date;".to_owned());
                "Date".to_owned()
            }
            Type::Time => {
                uses.push("use laravel::time::civil::Time;".to_owned());
                "Time".to_owned()
            }
            Type::Enum => {
                enums.push(enumeration(spec, name, field));
                enum_name(spec, name)
            }
        };
        let wrap = |ty: &str| {
            if field.optional {
                format!("Option<{ty}>")
            } else {
                ty.to_owned()
            }
        };
        columns.push(Column {
            attributes: if field.default.is_some()
                || field.counter.is_some()
                || file::is_files(field.ty)
            {
                vec!["#[default]".to_owned()]
            } else {
                Vec::new()
            },
            name: field.column(name),
            ty: wrap(&base),
        });
        if let Some(to) = field.to.as_ref().filter(|to| seen(to)) {
            if *to != spec.name {
                crate_uses.push(format!("use crate::models::{to};"));
            }
            relations.push(Column {
                attributes: vec!["#[belongs_to]".to_owned()],
                name: name.clone(),
                ty: format!("BelongsTo<{}>", wrap(to)),
            });
        }
    }
    uses.push(if relations.is_empty() {
        "use laravel::model::model;".to_owned()
    } else {
        "use laravel::model::{BelongsTo, model};".to_owned()
    });
    if !enums.is_empty() {
        uses.push("use laravel::Enum;".to_owned());
        uses.push("use serde::{Deserialize, Serialize};".to_owned());
    }
    uses.sort();
    uses.dedup();
    crate_uses.sort();
    crate_uses.dedup();
    Model {
        spec: path.to_owned(),
        name: spec.name.clone(),
        table: spec.table.clone(),
        about: spec.about.clone(),
        uses,
        crate_uses,
        enums,
        columns,
        relations,
    }
}

/// The create migration of `spec`.
pub(crate) fn create(path: &str, spec: &Spec, tables: &Tables) -> Migration {
    Migration {
        spec: path.to_owned(),
        table: spec.table.clone(),
        statements: spec
            .fields
            .iter()
            .flat_map(|(name, field)| {
                iter::once(column(spec, name, field, tables)).chain(guard(spec, name, field))
            })
            .collect(),
        indexes: spec
            .indexes
            .iter()
            .map(|index| index_statement(spec, index, ""))
            .chain(
                spec.fields
                    .iter()
                    .filter(|(_, field)| field.counter.is_some())
                    .map(|(name, _)| once(name)),
            )
            .collect(),
        counters: spec
            .fields
            .iter()
            .filter_map(|(name, field)| numbered(spec, name, field))
            .collect(),
        raw: false,
        single: spec.single,
    }
    .with_raw()
}

/// The alter migration that carries out `changes` on `spec`'s table.
pub(crate) fn alter(
    path: &str,
    spec: &Spec,
    old: &Spec,
    changes: &[Change],
    tables: &Tables,
) -> Migration {
    let statement = |change: &Change| match change {
        Change::DropIndex(index) => index_statement(old, index, "drop_"),
        Change::DropField(name, field) if field.ty == Type::Reference => {
            format!(
                "table.drop_constrained_foreign_id({:?})",
                field.column(name)
            )
        }
        Change::DropField(name, _) => format!("table.drop_column({name:?})"),
        // It is filled before it asks a value of every row.
        Change::AddField(name, field) if field.counter.is_some() => {
            let bare = Field {
                optional: true,
                counter: None,
                ..field.clone()
            };
            column(spec, name, &bare, tables)
        }
        Change::AddField(name, field) => column(spec, name, field, tables),
        // Only whether it may be empty changes of a reference, and its
        // foreign key stands: a change restates no constraint.
        Change::AlterField(name, field) if field.ty == Type::Reference => {
            let nullable = if field.optional { ".nullable()" } else { "" };
            format!(
                "table.foreign_id({:?}){nullable}.change()",
                field.column(name)
            )
        }
        Change::AlterField(name, field) => {
            format!("{}.change()", column(spec, name, field, tables))
        }
        Change::AddIndex(index) => index_statement(spec, index, ""),
    };
    let statements = changes
        .iter()
        .flat_map(|change| {
            let guard = match change {
                Change::AddField(name, field) => guard(spec, name, field),
                _ => None,
            };
            iter::once(statement(change)).chain(guard)
        })
        .collect();
    let added = || {
        changes.iter().filter_map(|change| match change {
            Change::AddField(name, field) => {
                numbered(spec, name, field).map(|counter| (name, counter))
            }
            _ => None,
        })
    };
    Migration {
        spec: path.to_owned(),
        table: spec.table.clone(),
        statements,
        indexes: added().map(|(name, _)| once(name)).collect(),
        counters: added().map(|(_, counter)| counter).collect(),
        raw: false,
        single: false,
    }
    .with_raw()
}

/// The blueprint statement that defines the column of `spec`'s `field`, whole: a
/// change restates every modifier, since Laravel drops the ones left out.
fn column(spec: &Spec, name: &str, field: &Field, tables: &Tables) -> String {
    let column = field.column(name);
    let mut out = match field.ty {
        Type::String => format!("table.string({column:?})"),
        Type::Text => format!("table.text({column:?})"),
        Type::Int => format!("table.integer({column:?})"),
        Type::Bigint => format!("table.big_integer({column:?})"),
        Type::Bool => format!("table.boolean({column:?})"),
        Type::Date => format!("table.date({column:?})"),
        Type::Time => format!("table.time({column:?})"),
        Type::Datetime => format!("table.timestamp({column:?})"),
        Type::Json => format!("table.json({column:?})"),
        // A row begins with no file.
        Type::File | Type::Files => format!("table.json({column:?}).default(db::raw!(\"'[]'\"))"),
        Type::Reference => format!("table.foreign_id({column:?})"),
        Type::Decimal => format!(
            "table.decimal({column:?}, {}, {})",
            field.precision.unwrap_or_default(),
            field.scale.unwrap_or_default()
        ),
        Type::Enum => {
            format!(
                "table.enumeration({column:?}, {:?})",
                field.values.as_deref().unwrap_or_default()
            )
        }
    };
    if field.ty == Type::String && field.max.is_some() {
        out.push_str(&format!(".length({})", field.longest()));
    }
    if field.optional {
        out.push_str(".nullable()");
    }
    match &field.default {
        Some(toml::Value::String(text)) => out.push_str(&format!(".default({text:?})")),
        // Rust reads a bare number as an `i32`.
        Some(toml::Value::Integer(number)) if i32::try_from(*number).is_err() => {
            out.push_str(&format!(".default({number}_i64)"));
        }
        Some(toml::Value::Integer(number)) => out.push_str(&format!(".default({number})")),
        Some(toml::Value::Boolean(flag)) => out.push_str(&format!(".default({flag})")),
        _ => {}
    }
    if let Some(counter) = &field.counter {
        let next = format!("nextval('{}')", Counter::sequence(&spec.table, name));
        let shown = literal(&counter.shown(field.ty, &next));
        out.push_str(&format!(".default(db::raw!({shown}))"));
    }
    if let Some(to) = field.to.as_ref().filter(|_| field.ty == Type::Reference) {
        let table = tables.get(to).cloned().unwrap_or_default();
        let action = match field.on_delete() {
            OnDelete::Restrict => "restrict_on_delete",
            OnDelete::Cascade => "cascade_on_delete",
            OnDelete::SetNull => "null_on_delete",
        };
        out.push_str(&format!(".references({table:?}).{action}()"));
    }
    out
}

/// The blueprint statement that keeps the column of `spec`'s `field` to what its form
/// can post, when it is a time: a whole minute of the day. PostgreSQL's type also
/// holds seconds, which an edit would lose, and `24:00`. A column that changes keeps
/// its constraint, and one that is dropped takes it along.
fn guard(spec: &Spec, name: &str, field: &Field) -> Option<String> {
    if field.ty != Type::Time {
        return None;
    }
    let constraint = guard_name(&spec.table, name);
    let condition = literal(&format!(
        "extract(second from \"{name}\") = 0 and \"{name}\" < '24:00'"
    ));
    Some(format!(
        "table.check({constraint:?}, db::raw!({condition}))"
    ))
}

/// The name of the guard of `column` in `table`: `<table>_<column>_minute`, bounded: two
/// columns of a long table would else share what PostgreSQL leaves of it.
fn guard_name(table: &str, column: &str) -> String {
    bounded(&format!("{table}_{column}"), "_minute", MAX_IDENTIFIER)
}

/// The name `start` with `end` after it, in `most` bytes at the most. PostgreSQL would cut
/// one longer than its longest identifier, and two names may then be one. Such a name is
/// shortened here, with the start of the whole name's SHA-256 before its `end`: it is of the
/// two alone, so it is the same each time it is made.
pub(crate) fn bounded(start: &str, end: &str, most: usize) -> String {
    let whole = format!("{start}{end}");
    if whole.len() <= most {
        return whole;
    }
    let digest = digest(&whole);
    let hash = digest.trim_start_matches("sha256:");
    let end = format!("_{}{end}", hash.get(..GUARD_HASH).unwrap_or(hash));
    let start = whole.get(..most.saturating_sub(end.len()));
    format!("{}{end}", start.unwrap_or_default())
}

/// The blueprint statement by which no two rows have the same `column`.
fn once(column: &str) -> String {
    format!("table.unique([{column:?}])")
}

/// The blueprint statement for `index` over `spec`'s columns: `index` or
/// `unique`, after `prefix` (`drop_` to drop it).
fn index_statement(spec: &Spec, index: &Index, prefix: &str) -> String {
    let columns: Vec<String> = index
        .fields
        .iter()
        .map(|name| {
            spec.field(name)
                .map_or_else(|| name.clone(), |field| field.column(name))
        })
        .collect();
    let method = if index.unique { "unique" } else { "index" };
    format!("table.{prefix}{method}({columns:?})")
}

/// The name Laravel gives the unique `index` of `spec`, as PostgreSQL keeps
/// it: cut to its longest identifier.
pub(crate) fn unique_name(spec: &Spec, index: &Index) -> String {
    let columns: Vec<String> = index
        .fields
        .iter()
        .map(|name| {
            spec.field(name)
                .map_or_else(|| name.clone(), |field| field.column(name))
        })
        .collect();
    let mut name = format!("{}_{}_unique", spec.table, columns.join("_"));
    name.truncate(MAX_IDENTIFIER);
    name
}
