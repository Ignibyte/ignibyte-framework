//! What of an entity anyone may see, signed in or not: its `[public]` names the
//! fields, and may keep to the rows whose `enum` has some values. A page for
//! anyone shows a row of it and nothing else, and a row it leaves out is not
//! there.

use serde::Deserialize;

use crate::entity;
use crate::entity::spec::Spec;
use crate::entity::spec::Type;
use crate::rules;

/// The `[public]` of an entity.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Public {
    /// The fields anyone may see, in the order a page shows them.
    pub(crate) fields: Vec<String>,
    /// The `enum` that says which rows anyone may see; every row when left out.
    pub(crate) when: Option<String>,
    /// Its values that do.
    #[serde(default)]
    pub(crate) is: Vec<String>,
}

impl Public {
    /// Why it cannot be of `spec`, one line each.
    pub(crate) fn problems(&self, spec: &Spec) -> Vec<String> {
        let mut out = Vec::new();
        if spec.owner.is_some() {
            out.push(
                "it has an `owner` and a `[public]`: a row that is a user's own is no one \
                 else's to see"
                    .to_owned(),
            );
        }
        if self.fields.is_empty() {
            out.push("its `[public]` names no field in `fields`".to_owned());
        }
        for (at, name) in self.fields.iter().enumerate() {
            if self.fields.iter().take(at).any(|other| other == name) {
                out.push(format!("its `[public]` names `{name}` twice"));
            }
            match spec.field(name) {
                None => out.push(format!(
                    "its `[public]` names `{name}`, which is none of its fields"
                )),
                Some(field) if field.read.is_some() => out.push(format!(
                    "its `[public]` names `{name}`, which is for some roles alone"
                )),
                Some(field) if field.ty == Type::Json => out.push(format!(
                    "its `[public]` names `{name}`, a `json`, which no page shows"
                )),
                Some(field) if entity::is_files(field.ty) => out.push(format!(
                    "its `[public]` names `{name}`, a {}, which is given back to whoever may \
                     read the row alone",
                    field.ty.name()
                )),
                Some(field) if field.ty == Type::Reference => out.push(format!(
                    "its `[public]` names `{name}`, a reference, which would show a row of \
                     another entity's"
                )),
                Some(_) => {}
            }
        }
        match (&self.when, self.is.is_empty()) {
            (None, false) => {
                out.push("its `[public]` has `is`, and no `when` for it to be of".to_owned());
            }
            (Some(name), empty) => out.extend(self.kept(spec, name, empty)),
            (None, true) => {}
        }
        out
    }

    /// Why `when`, `name`, cannot say which rows of `spec` are public.
    fn kept(&self, spec: &Spec, name: &str, empty: bool) -> Vec<String> {
        let Some(field) = spec.field(name).filter(|field| field.ty == Type::Enum) else {
            return vec![format!(
                "its `[public]` is `when` `{name}`, which is no `enum` of the entity"
            )];
        };
        if empty {
            return vec![format!(
                "its `[public]` is `when` `{name}` is none of its values: `is` is empty"
            )];
        }
        let values = field.values.as_deref().unwrap_or_default();
        self.is
            .iter()
            .filter(|value| !values.contains(value))
            .map(|value| {
                format!(
                    "its `[public]` is `when` `{name}` is `{value}`, which is none of its `values`"
                )
            })
            .collect()
    }

    /// The filter of a query that keeps the rows of `spec` anyone may see, as
    /// Rust; none when every row is.
    pub(crate) fn filter(&self, spec: &Spec) -> Option<String> {
        let name = self.when.as_deref()?;
        let ty = entity::enum_name(spec, name);
        let values: Vec<String> = self
            .is
            .iter()
            .map(|value| format!("{ty}::{}", rules::pascal(value)))
            .collect();
        Some(format!(
            "{}::{name}.is_in([{}])",
            spec.name,
            values.join(", ")
        ))
    }

    /// The `enum` type its filter names, when it has one.
    pub(crate) fn kind(&self, spec: &Spec) -> Option<String> {
        self.when
            .as_deref()
            .map(|name| entity::enum_name(spec, name))
    }

    /// Its text in a spec.
    pub(crate) fn text(&self) -> String {
        let mut out = format!("\n[public]\n{}", entity::array("fields", &self.fields));
        if let Some(when) = &self.when {
            out.push_str(&format!("when = {}\n", entity::quote(when)));
            out.push_str(&entity::array("is", &self.is));
        }
        out
    }
}
