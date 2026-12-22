//! What an action on a row does to it, when its spec says so: `sets` fields of
//! the row to values, `clears` optional ones, or `deletes` it. Its body is then
//! generated, and it is no seam.

use std::collections::BTreeMap;

use serde::Serialize;
use toml::Value;

use crate::clock;
use crate::entity;
use crate::entity::Field;
use crate::entity::Type;
use crate::rules;
use crate::seed;

/// What `today` stands for in `sets`: the date the action is run on, in UTC.
const TODAY: &str = "today";

/// What `now` stands for in `sets`: the moment the action is run.
const NOW: &str = "now";

/// What `user` stands for in `sets`: the one who runs it.
const USER_VALUE: &str = "user";

/// The model of a user.
const USER: &str = "User";

/// The fields of a row an action never writes: the database gives them.
const GIVEN: [&str; 3] = ["id", "created_at", "updated_at"];

/// What an action's spec says it does to the row it is on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Says<'spec> {
    /// The fields it sets, and to what.
    pub(super) sets: &'spec BTreeMap<String, Value>,
    /// The optional fields it sets to none.
    pub(super) clears: &'spec [String],
    /// Whether it deletes the row.
    pub(super) deletes: bool,
}

/// What the generated body is given.
#[derive(Debug, Clone, Serialize)]
pub(super) struct Body {
    /// Each value written, as `column: <Rust>`; none when it deletes.
    lines: Vec<String>,
    /// Whether it deletes the row.
    deletes: bool,
    /// Whether it reads who runs it.
    user: bool,
    /// Whether it reads its form.
    input: bool,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The models it names, as the items of a `use` list.
    models: String,
    /// The table of the row, whose list it goes to when it deleted the row.
    table: String,
    /// The module of the row's crud.
    file: String,
    /// What it does, as a sentence.
    says: String,
}

impl Says<'_> {
    /// Whether it says anything, so that its body is generated.
    pub(super) fn is_declared(&self) -> bool {
        !self.sets.is_empty() || !self.clears.is_empty() || self.deletes
    }
}

/// The field `name` of `spec`, which an action may write.
fn written<'spec>(spec: &'spec entity::Spec, name: &str) -> Option<&'spec Field> {
    spec.field(name).filter(|_| !GIVEN.contains(&name))
}

/// What is wrong with `says`, of an action on `target` with the form `form`,
/// that `writes` the entities named, and is for anyone when `is_public`.
pub(super) fn problems(
    says: Says<'_>,
    target: Option<&entity::Spec>,
    form: &[(String, Field)],
    writes: &[String],
    is_public: bool,
    referring: &[String],
) -> Vec<String> {
    if !says.is_declared() {
        return Vec::new();
    }
    let Some(target) = target else {
        return vec![
            "`sets`, `clears` and `deletes` say what is done to the row an action is `on`, and \
             it is on none"
                .to_owned(),
        ];
    };
    let mut out = Vec::new();
    if !writes.contains(&target.name) {
        out.push(format!(
            "it `sets`, `clears` or `deletes` a row of `{}`, which `writes` does not name",
            target.name
        ));
    }
    if is_public {
        out.push(
            "it is for anyone, whose post a body written by hand judges; `sets`, `clears` and \
             `deletes` are for a signed-in user's"
                .to_owned(),
        );
    }
    if says.deletes {
        if !says.sets.is_empty() || !says.clears.is_empty() {
            out.push("`deletes` the row, so it `sets` and `clears` nothing".to_owned());
        }
        if target.single {
            out.push(format!(
                "`deletes` the one row of `{}`, which the app always has",
                target.name
            ));
        }
        if !referring.is_empty() {
            out.push(format!(
                "`deletes` a row of `{}`, which {} refer to and keep, so it may be kept; its \
                 crud's delete says why",
                target.name,
                referring.join(", ")
            ));
        }
    }
    for (name, value) in says.sets {
        let what = format!("`sets.{name}`");
        match written(target, name) {
            None => out.push(format!(
                "{what} is no field of `{}` it may write",
                target.name
            )),
            Some(field) => out.extend(value_problems(&what, field, value, form)),
        }
    }
    for name in says.clears {
        let what = format!("`clears` names `{name}`,");
        match written(target, name) {
            None => out.push(format!("{what} no field of `{}` it may write", target.name)),
            Some(field) if !field.optional => {
                out.push(format!("{what} which is required, so it is never none"));
            }
            Some(field) if entity::is_files(field.ty) => {
                out.push(format!(
                    "{what} which keeps files, which its row's page removes"
                ));
            }
            Some(_) if says.sets.contains_key(name) => {
                out.push(format!("{what} which it `sets` too"));
            }
            Some(_) => {}
        }
    }
    out
}

/// The field of the form `value` names as `{field}`, when it is one.
fn named(value: &Value) -> Option<&str> {
    value
        .as_str()?
        .strip_prefix('{')?
        .strip_suffix('}')
        .filter(|name| rules::is_snake(name))
}

/// What is wrong with setting `field` to `value`, said of `what`.
fn value_problems(
    what: &str,
    field: &Field,
    value: &Value,
    form: &[(String, Field)],
) -> Vec<String> {
    if field.counter.is_some() || entity::is_files(field.ty) || field.ty == Type::Json {
        return vec![format!(
            "{what} is a counter, a file or a `json`, which an action does not set"
        )];
    }
    if let Some(name) = named(value) {
        let Some((_, posted)) = form.iter().find(|(other, _)| other == name) else {
            return vec![format!(
                "{what} is `{{{name}}}`, which is no field of its form"
            )];
        };
        let same = posted.ty == field.ty
            && posted.to == field.to
            && posted.ty != Type::Enum
            && (field.optional || !posted.optional);
        return if same {
            Vec::new()
        } else {
            vec![format!(
                "{what} is `{{{name}}}`, a field of its form that the row's cannot hold as it is: \
                 another type, an `enum`, or optional where the row's is required"
            )]
        };
    }
    let fits = match (field.ty, value) {
        (Type::Enum, Value::String(text)) => {
            field.values.as_deref().unwrap_or_default().contains(text)
        }
        (Type::Bool, Value::Boolean(_)) | (Type::Int | Type::Bigint, Value::Integer(_)) => true,
        (Type::String | Type::Text, Value::String(text)) => !text.contains(['{', '}']),
        (Type::Date, Value::String(text)) => text == TODAY,
        (Type::Time, Value::String(text)) => clock::read(text).is_some(),
        (Type::Datetime, Value::String(text)) => text == NOW,
        (Type::Reference, Value::String(text)) => {
            text == USER_VALUE && field.to.as_deref() == Some(USER)
        }
        _ => false,
    };
    if fits {
        Vec::new()
    } else {
        vec![format!(
            "{what} is `{}`, which the field cannot be: one of an `enum`'s values, `true` or \
             `false`, a number, a text, `{TODAY}` for a date, `HH:MM` for a time, `{NOW}` \
             for a moment, `{USER_VALUE}` for a `reference` to `User`, or `{{field}}` of its form",
            seed::inline(value)
        )]
    }
}

/// The Rust type of `field` of `spec`'s model, with the `use` line it needs.
fn rust_type(spec: &entity::Spec, name: &str, field: &Field) -> (String, Option<&'static str>) {
    match field.ty {
        Type::String | Type::Text => ("String".to_owned(), None),
        Type::Int => ("i32".to_owned(), None),
        Type::Bigint => ("i64".to_owned(), None),
        Type::Bool => ("bool".to_owned(), None),
        Type::Reference => ("u64".to_owned(), None),
        Type::Decimal => ("Decimal".to_owned(), Some("use laravel::numeric::Decimal;")),
        Type::Date => ("Date".to_owned(), Some("use laravel::time::civil::Date;")),
        Type::Time => ("Time".to_owned(), Some("use laravel::time::civil::Time;")),
        Type::Datetime => (
            "Timestamp".to_owned(),
            Some("use laravel::time::Timestamp;"),
        ),
        Type::Json | Type::File | Type::Files => ("serde_json::Value".to_owned(), None),
        Type::Enum => (entity::enum_name(spec, name), None),
    }
}

/// The body that does what `says` says to a row of `target`, on whose form are
/// `form`; its problems were held first.
pub(super) fn body(says: Says<'_>, target: &entity::Spec, form: &[(String, Field)]) -> Body {
    let mut lines = Vec::new();
    let mut lines_used = Vec::new();
    let mut models = vec![USER.to_owned()];
    let (mut reads_user, mut reads_input) = (false, false);
    for (name, value) in says.sets {
        let Some(field) = target.field(name) else {
            continue;
        };
        let expression = if let Some(posted) = named(value) {
            reads_input = true;
            let posted_field = form.iter().find(|(other, _)| other == posted);
            let column =
                posted_field.map_or_else(|| posted.to_owned(), |(_, one)| one.column(posted));
            let copied = !matches!(field.ty, Type::String | Type::Text | Type::Decimal);
            let read = if copied {
                format!("input.{column}")
            } else {
                format!("input.{column}.clone()")
            };
            // A required field of the form into an optional one of the row.
            if field.optional && posted_field.is_some_and(|(_, one)| !one.optional) {
                format!("Some({read})")
            } else {
                read
            }
        } else {
            let bare = match (field.ty, value) {
                (Type::Enum, Value::String(text)) => {
                    let enumeration = entity::enum_name(target, name);
                    models.push(enumeration.clone());
                    format!("{enumeration}::{}", rules::pascal(text))
                }
                (Type::Date, _) => {
                    lines_used.push("use laravel::time::today;".to_owned());
                    "today()".to_owned()
                }
                (Type::Time, Value::String(text)) => {
                    lines_used.push("use laravel::time::civil;".to_owned());
                    let (hour, minute) = clock::read(text).unwrap_or_default();
                    format!("civil::time({hour}, {minute}, 0, 0)")
                }
                (Type::Datetime, _) => "laravel::now()".to_owned(),
                (Type::Reference, _) => {
                    reads_user = true;
                    "user.id".to_owned()
                }
                (Type::String | Type::Text, Value::String(text)) => format!("{text:?}.to_owned()"),
                (_, other) => seed::inline(other),
            };
            if field.optional {
                format!("Some({bare})")
            } else {
                bare
            }
        };
        lines.push(format!("{}: {expression}", field.column(name)));
    }
    for name in says.clears {
        let Some(field) = target.field(name) else {
            continue;
        };
        let (ty, needed) = rust_type(target, name, field);
        lines_used.extend(needed.map(str::to_owned));
        if field.ty == Type::Enum {
            models.push(ty.clone());
        }
        lines.push(format!("{}: None::<{ty}>", field.column(name)));
    }
    lines_used.sort();
    lines_used.dedup();
    models.sort();
    models.dedup();
    let row = target.file().replace('_', " ");
    let says_text = if says.deletes {
        format!("Deletes the {row}, and goes to the list of them.")
    } else {
        format!("Writes what its spec says of the {row}, and goes back to it.")
    };
    Body {
        lines,
        deletes: says.deletes,
        user: reads_user,
        input: reads_input,
        uses: lines_used,
        models: models.join(", "),
        table: target.table.clone(),
        file: target.file(),
        says: says_text,
    }
}

/// The spec's text of `says`, after its other keys.
pub(super) fn text(says: Says<'_>) -> String {
    let mut out = String::new();
    if !says.clears.is_empty() {
        out.push_str(&entity::array("clears", says.clears));
    }
    if says.deletes {
        out.push_str("deletes = true\n");
    }
    if !says.sets.is_empty() {
        out.push_str("\n[sets]\n");
        for (name, value) in says.sets {
            out.push_str(&format!("{name} = {}\n", seed::inline(value)));
        }
    }
    out
}

/// The values `make:action --sets <field>=<value>` gives: `true` and `false` a
/// bool, a whole number an integer, and anything else a text.
///
/// # Errors
///
/// One that is not `<field>=<value>`, or names a field twice.
pub(super) fn given(sets: &[String]) -> Result<BTreeMap<String, Value>, String> {
    let mut out = BTreeMap::new();
    for one in sets {
        let Some((name, value)) = one.split_once('=') else {
            return Err(format!(
                "`--sets {one}` is `<field>=<value>`, as `status=closed`"
            ));
        };
        let value = match value {
            "true" => Value::Boolean(true),
            "false" => Value::Boolean(false),
            _ => value
                .parse::<i64>()
                .map_or_else(|_| Value::String(value.to_owned()), Value::Integer),
        };
        if out.insert(name.to_owned(), value).is_some() {
            return Err(format!("`--sets` names `{name}` twice"));
        }
    }
    Ok(out)
}
