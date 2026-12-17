//! The rows an entity's spec keeps as they are: a `[[guard]]` names a field, the
//! values of it that keep a row, what they keep it from, and why. The crud
//! leaves such a row out in the statement that writes.

use serde::Deserialize;

use crate::entity;
use crate::entity::spec::Spec;
use crate::entity::spec::Type;

/// One guard of an entity.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Guard {
    /// What it keeps a row from.
    pub(crate) on: Vec<Write>,
    /// The field, an `enum`.
    pub(crate) field: String,
    /// The values of it that keep the row.
    pub(crate) is: Vec<String>,
    /// What the page says, as a sentence.
    pub(crate) says: String,
}

/// What may be done to a row that is there.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Write {
    /// Save an edit of it.
    Edit,
    /// Delete it.
    Delete,
}

impl Write {
    /// Its name in a spec.
    const fn name(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Delete => "delete",
        }
    }
}

impl Guard {
    /// Why it cannot guard the rows of `spec`, one line each.
    pub(crate) fn problems(&self, spec: &Spec) -> Vec<String> {
        let name = &self.field;
        let mut out = Vec::new();
        if self.on.is_empty() {
            out.push(format!(
                "the guard by `{name}` is `on` nothing: `\"edit\"`, `\"delete\"` or both"
            ));
        }
        match spec.field(name) {
            Some(field) if field.ty == Type::Enum && !field.optional => {
                let values = field.values.as_deref().unwrap_or_default();
                if self.is.is_empty() {
                    out.push(format!("the guard by `{name}` has no value in `is`"));
                }
                let unknown = self.is.iter().filter(|value| !values.contains(value));
                out.extend(unknown.map(|value| {
                    format!("a guard is by `{name} = {value}`, which is none of its `values`")
                }));
            }
            _ => out.push(format!(
                "a guard is by `{name}`, which is no required `enum` of the entity"
            )),
        }
        if self.says.trim().is_empty() || self.says.chars().any(char::is_control) {
            out.push(format!(
                "the guard by `{name}` does not say why in `says`, on one line"
            ));
        }
        out
    }

    /// Its text in a spec.
    pub(crate) fn text(&self) -> String {
        let on: Vec<String> = self.on.iter().map(|one| one.name().to_owned()).collect();
        format!(
            "\n[[guard]]\non = {}\nfield = {}\nis = {}\nsays = {}\n",
            entity::list(&on),
            entity::quote(&self.field),
            entity::list(&self.is),
            entity::quote(&self.says)
        )
    }
}
