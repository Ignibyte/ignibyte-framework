//! What an alter migration must do to take a table from its snapshot to its
//! spec, and the differences an alter refuses.

use crate::entity::file;
use crate::entity::spec::{Field, Index, Spec, Type};

/// Whether an alter may drop a column, with what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drops {
    /// A removed field is refused.
    Refused,
    /// A removed field drops its column.
    Allowed,
}

/// One step of an alter migration. The steps come in the order the
/// migration runs them: indexes dropped, columns dropped, columns added,
/// columns changed, indexes made.
#[derive(Debug, PartialEq)]
pub(crate) enum Change {
    /// An index the spec no longer has.
    DropIndex(Index),
    /// A field the spec no longer has.
    DropField(String, Field),
    /// A field the spec gained.
    AddField(String, Field),
    /// A field whose column changes: the whole new definition.
    AlterField(String, Field),
    /// An index the spec gained.
    AddIndex(Index),
}

/// The steps from `old`, the snapshot, to `new`, the spec; none when the
/// table needs no change.
///
/// # Errors
///
/// One line for each difference an alter refuses, each starting with
/// `path`: a renamed table, `single` changed, a removed field unless `allowed`, a field
/// added as required with no default, a type changed to one that is not a
/// widening of it, a column made to hold less, a reference pointed elsewhere,
/// an optional field made required, or a field added with the column of one
/// removed.
pub(crate) fn changes(
    path: &str,
    old: &Spec,
    new: &Spec,
    allowed: Drops,
) -> Result<Vec<Change>, Vec<String>> {
    let mut problems = Vec::new();
    if old.table != new.table {
        problems.push(format!(
            "{path}: `table` is `{}`, and its snapshot's is `{}`; an alter never renames a \
             table, so restore `table`",
            new.table, old.table
        ));
    }
    if old.single != new.single {
        problems.push(format!(
            "{path}: `single` is `{}`, and its snapshot's is `{}`; the one row is written by the \
             create migration alone, so restore `single`",
            new.single, old.single
        ));
    }
    let mut drops = Vec::new();
    let mut adds = Vec::new();
    let mut alters = Vec::new();
    for (name, field) in &old.fields {
        if new.field(name).is_some() {
            continue;
        }
        if allowed == Drops::Refused {
            problems.push(format!(
                "{path}: field `{name}` is removed; `ignibyte regenerate --allow-drop` writes \
                 a migration that drops its column and the column's data"
            ));
        }
        drops.push(Change::DropField(name.clone(), field.clone()));
    }
    for (name, field) in &new.fields {
        match old.field(name) {
            // A field of files begins every row with none.
            None if !field.optional
                && field.default.is_none()
                && field.counter.is_none()
                && !file::is_files(field.ty) =>
            {
                problems.push(format!(
                    "{path}: field `{name}` is added as required with no `default`; give it \
                 `default = …` or `optional = true`, since PostgreSQL cannot add a NOT NULL \
                 column to a table with rows"
                ));
            }
            None => {
                // An alter adds before it drops, whatever order it is written in.
                let column = field.column(name);
                let held = old.fields.iter().find(|(other, field)| {
                    new.field(other).is_none() && field.column(other) == column
                });
                if let Some((other, _)) = held {
                    problems.push(format!(
                        "{path}: field `{name}` is added with the column `{column}`, which the \
                         removed field `{other}` still holds; take `{other}` out, regenerate, and \
                         then add `{name}`"
                    ));
                }
                adds.push(Change::AddField(name.clone(), field.clone()));
            }
            Some(before) if field.is_column_of(before) => {}
            Some(before) => match refusal(before, field) {
                Some(reason) => problems.push(format!("{path}: field `{name}` {reason}")),
                None => alters.push(Change::AlterField(name.clone(), field.clone())),
            },
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    // An index over a dropped field goes with it, and one over a changed
    // field is unaffected: only the index list itself is compared.
    let gone = old
        .indexes
        .iter()
        .filter(|index| !new.indexes.contains(index));
    let made = new
        .indexes
        .iter()
        .filter(|index| !old.indexes.contains(index));
    let mut out: Vec<Change> = gone.cloned().map(Change::DropIndex).collect();
    out.extend(drops);
    out.extend(adds);
    out.extend(alters);
    out.extend(made.cloned().map(Change::AddIndex));
    Ok(out)
}

/// Why the change from `before` to `after` is not an alter, to follow
/// ``field `<name>` ``; none when it is one.
fn refusal(before: &Field, after: &Field) -> Option<String> {
    let widening = matches!(
        (before.ty, after.ty),
        (Type::String | Type::Text, Type::String | Type::Text) | (Type::Int, Type::Bigint)
    );
    if before.ty != after.ty && !widening {
        return Some(format!(
            "changes type from `{}` to `{}`, which is not an alter; drop the field and add \
             it (`--allow-drop`), or write a data migration",
            before.ty.name(),
            after.ty.name()
        ));
    }
    if !after.has_counter_of(before) {
        return Some(
            "gains, loses or changes its `counter`, which an alter does not write; add a new \
             field with the counter, and drop this one (`--allow-drop`)"
                .to_owned(),
        );
    }
    if after.ty == Type::Reference
        && (before.to != after.to || before.on_delete() != after.on_delete())
    {
        return Some(
            "is a reference whose `to` or `on_delete` changes, which `regenerate` does not \
             write; drop the field and add it (`--allow-drop`), or write the migration"
                .to_owned(),
        );
    }
    if let Some(reason) = narrowing(before, after) {
        return Some(format!(
            "{reason}, which a row may not fit; write a data migration"
        ));
    }
    if before.optional && !after.optional {
        return Some(
            "becomes required, which a row holding NULL would refuse; write a data migration"
                .to_owned(),
        );
    }
    None
}

/// How the column of `after` holds less than that of `before`, to follow
/// ``field `<name>` ``; none when it holds as much.
fn narrowing(before: &Field, after: &Field) -> Option<String> {
    match (before.ty, after.ty) {
        (Type::Text, Type::String) => Some(format!(
            "becomes a `string` of at most {} characters",
            after.longest()
        )),
        (Type::String, Type::String) if after.longest() < before.longest() => Some(format!(
            "has its `max` cut from {} to {}",
            before.longest(),
            after.longest()
        )),
        (Type::Decimal, Type::Decimal) => {
            let digits = |field: &Field| {
                let (precision, scale) = (field.precision?, field.scale?);
                Some((precision.checked_sub(scale)?, scale))
            };
            let ((whole, scale), (new_whole, new_scale)) = (digits(before)?, digits(after)?);
            (new_whole < whole || new_scale < scale)
                .then(|| "has fewer digits on one side of its point".to_owned())
        }
        (Type::Enum, Type::Enum) => {
            let kept = after.values.as_deref().unwrap_or_default();
            let lost = before
                .values
                .iter()
                .flatten()
                .find(|value| !kept.contains(value))?;
            Some(format!("loses the value `{lost}`"))
        }
        _ => None,
    }
}
