//! What an alter migration must do to take a table from its snapshot to its
//! spec, and the differences an alter refuses.

use crate::entity::spec::{Field, Index, Spec, Type};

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
/// `path`: a renamed table, a removed field without `allow_drop`, a field
/// added as required with no default, a type changed to one that is not a
/// widening of it, a reference pointed elsewhere, or an optional field made
/// required.
pub(crate) fn changes(
    path: &str,
    old: &Spec,
    new: &Spec,
    allow_drop: bool,
) -> Result<Vec<Change>, Vec<String>> {
    let mut problems = Vec::new();
    if old.table != new.table {
        problems.push(format!(
            "{path}: `table` is `{}`, and its snapshot's is `{}`; an alter never renames a \
             table, so restore `table`",
            new.table, old.table
        ));
    }
    let mut drops = Vec::new();
    let mut adds = Vec::new();
    let mut alters = Vec::new();
    for (name, field) in &old.fields {
        if new.field(name).is_some() {
            continue;
        }
        if !allow_drop {
            problems.push(format!(
                "{path}: field `{name}` is removed; `ignibyte regenerate --allow-drop` writes \
                 a migration that drops its column and the column's data"
            ));
        }
        drops.push(Change::DropField(name.clone(), field.clone()));
    }
    for (name, field) in &new.fields {
        match old.field(name) {
            None if !field.optional && field.default.is_none() => problems.push(format!(
                "{path}: field `{name}` is added as required with no `default`; give it \
                 `default = …` or `optional = true`, since PostgreSQL cannot add a NOT NULL \
                 column to a table with rows"
            )),
            None => adds.push(Change::AddField(name.clone(), field.clone())),
            Some(before) if before == field => {}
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
    if after.ty == Type::Reference
        && (before.to != after.to || before.on_delete() != after.on_delete())
    {
        return Some(
            "is a reference whose `to` or `on_delete` changes, which `regenerate` does not \
             write; drop the field and add it (`--allow-drop`), or write the migration"
                .to_owned(),
        );
    }
    if before.optional && !after.optional {
        return Some(
            "becomes required, which a row holding NULL would refuse; write a data migration"
                .to_owned(),
        );
    }
    None
}
