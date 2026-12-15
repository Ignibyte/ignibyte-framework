//! What an entity's spec becomes in Laravel Rust's terms: the schema
//! builder's statements, the model's fields and the TypeScript type. The
//! templates lay these out; they decide nothing.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::entity::diff::Change;
use crate::entity::spec::{Field, Index, MAX_IDENTIFIER, OnDelete, Spec, Type};
use crate::rules;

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
#[derive(Debug, Serialize)]
pub(crate) struct Enumeration {
    /// The enum's name: the model's, then the field's.
    name: String,
    /// The field.
    field: String,
    /// The variants, with the value each is stored as.
    variants: Vec<Variant>,
}

/// One variant of an [`Enumeration`].
#[derive(Debug, Serialize)]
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
}

/// What the TypeScript type's template is given.
#[derive(Debug, Serialize)]
pub(crate) struct Interface {
    /// The spec's path, for the header.
    spec: String,
    /// The interface's name.
    name: String,
    /// The type aliases of the enums, each its lines.
    aliases: Vec<String>,
    /// The fields between `id` and the timestamps.
    fields: Vec<Column>,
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
            Type::Json => "serde_json::Value".to_owned(),
            Type::Reference => "u64".to_owned(),
            Type::Decimal => {
                uses.push("use laravel::numeric::Decimal;".to_owned());
                "Decimal".to_owned()
            }
            Type::Date => {
                uses.push("use laravel::time::civil::Date;".to_owned());
                "Date".to_owned()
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
            attributes: field
                .default
                .iter()
                .map(|_| "#[default]".to_owned())
                .collect(),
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
            .map(|(name, field)| column(name, field, tables))
            .collect(),
        indexes: spec
            .indexes
            .iter()
            .map(|index| index_statement(spec, index, ""))
            .collect(),
    }
}

/// The alter migration that carries out `changes` on `spec`'s table.
pub(crate) fn alter(
    path: &str,
    spec: &Spec,
    old: &Spec,
    changes: &[Change],
    tables: &Tables,
) -> Migration {
    let statements = changes
        .iter()
        .map(|change| match change {
            Change::DropIndex(index) => index_statement(old, index, "drop_"),
            Change::DropField(name, field) if field.ty == Type::Reference => {
                format!(
                    "table.drop_constrained_foreign_id({:?})",
                    field.column(name)
                )
            }
            Change::DropField(name, _) => format!("table.drop_column({name:?})"),
            Change::AddField(name, field) => column(name, field, tables),
            // Only whether it may be empty changes of a reference, and its
            // foreign key stands: a change restates no constraint.
            Change::AlterField(name, field) if field.ty == Type::Reference => {
                let nullable = if field.optional { ".nullable()" } else { "" };
                format!(
                    "table.foreign_id({:?}){nullable}.change()",
                    field.column(name)
                )
            }
            Change::AlterField(name, field) => format!("{}.change()", column(name, field, tables)),
            Change::AddIndex(index) => index_statement(spec, index, ""),
        })
        .collect();
    Migration {
        spec: path.to_owned(),
        table: spec.table.clone(),
        statements,
        indexes: Vec::new(),
    }
}

/// The blueprint statement that defines the column of `field`, whole: a
/// change restates every modifier, since Laravel drops the ones left out.
fn column(name: &str, field: &Field, tables: &Tables) -> String {
    let column = field.column(name);
    let mut out = match field.ty {
        Type::String => format!("table.string({column:?})"),
        Type::Text => format!("table.text({column:?})"),
        Type::Int => format!("table.integer({column:?})"),
        Type::Bigint => format!("table.big_integer({column:?})"),
        Type::Bool => format!("table.boolean({column:?})"),
        Type::Date => format!("table.date({column:?})"),
        Type::Datetime => format!("table.timestamp({column:?})"),
        Type::Json => format!("table.json({column:?})"),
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
    if let Some(max) = field.max {
        out.push_str(&format!(".length({max})"));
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

/// The TypeScript type of `spec`'s rows, as the model serializes them.
pub(crate) fn interface(path: &str, spec: &Spec) -> Interface {
    let mut aliases = Vec::new();
    let mut fields = Vec::new();
    for (name, field) in &spec.fields {
        let base = match field.ty {
            Type::String | Type::Text | Type::Decimal | Type::Date | Type::Datetime => {
                "string".to_owned()
            }
            Type::Int | Type::Bigint | Type::Reference => "number".to_owned(),
            Type::Bool => "boolean".to_owned(),
            Type::Json => "unknown".to_owned(),
            Type::Enum => {
                let alias = enum_name(spec, name);
                aliases.push(union(&alias, field.values.as_deref().unwrap_or_default()));
                alias
            }
        };
        fields.push(Column {
            attributes: Vec::new(),
            name: field.column(name),
            ty: if field.optional {
                format!("{base} | null")
            } else {
                base
            },
        });
    }
    Interface {
        spec: path.to_owned(),
        name: spec.name.clone(),
        aliases,
        fields,
    }
}

/// The alias `name` for the union of `values`, on one line when it fits the
/// formatter's width, and one value a line when it does not.
fn union(name: &str, values: &[String]) -> String {
    let quoted: Vec<String> = values.iter().map(|value| format!("'{value}'")).collect();
    let line = format!("export type {name} = {};", quoted.join(" | "));
    if line.len() <= rules::TS_WIDTH {
        return line;
    }
    let rows: Vec<String> = quoted
        .iter()
        .map(|value| format!("    | {value}"))
        .collect();
    format!("export type {name} =\n{};", rows.join("\n"))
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
