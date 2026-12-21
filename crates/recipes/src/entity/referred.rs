//! The rows of another entity that name a row of this one: a `[[referred]]` of an
//! entity's spec names that entity (`from`), its reference to this one (`by`), its
//! fields a list shows (`columns`) and what the list is called. The crud's page of
//! a row lists them under its fields.

use serde::Deserialize;

use crate::entity;
use crate::entity::spec::Spec;
use crate::entity::spec::Type;
use crate::rules;

/// How many rows a list shows when its spec says none.
pub(crate) const MOST: u32 = 20;

/// The most rows a list may show: a row page is no list of its own.
const MOST_AT_ALL: u32 = 100;

/// One list of the rows that name a row.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Referred {
    /// The entity whose rows name it.
    pub(crate) from: String,
    /// The reference of `from` that names it.
    pub(crate) by: String,
    /// The fields of `from` the list shows, the first a link to the row.
    pub(crate) columns: Vec<String>,
    /// What the list is called; `from`'s table, in words, when none.
    pub(crate) label: Option<String>,
    /// How many rows it shows, the newest first; [`MOST`] when none.
    pub(crate) most: Option<u32>,
}

impl Referred {
    /// Its text in a spec.
    pub(crate) fn text(&self) -> String {
        let mut out = format!(
            "\n[[referred]]\nfrom = {}\nby = {}\ncolumns = {}\n",
            entity::quote(&self.from),
            entity::quote(&self.by),
            entity::list(&self.columns)
        );
        if let Some(label) = &self.label {
            out.push_str(&format!("label = {}\n", entity::quote(label)));
        }
        if let Some(most) = self.most {
            out.push_str(&format!("most = {most}\n"));
        }
        out
    }

    /// What the list is called, given `from`'s spec.
    pub(crate) fn called(&self, from: &Spec) -> String {
        self.label
            .clone()
            .unwrap_or_else(|| rules::sentence(&from.table))
    }

    /// Why `spec`, whose rows the list is of, cannot be shown so on the page of a
    /// row of `to`, one line each. `crudded` says whether `from` has a crud.
    pub(crate) fn problems(&self, to: &Spec, from: Option<&Spec>, crudded: bool) -> Vec<String> {
        let what = format!("the `[[referred]]` from `{}`", self.from);
        let Some(from) = from else {
            return vec![format!("{what} names no entity of the app's")];
        };
        let mut out = Vec::new();
        if !crudded {
            out.push(format!(
                "{what} names an entity with no crud, whose rows have no page to open; \
                 `ignibyte make:crud {}` makes it",
                self.from
            ));
        }
        match from.field(&self.by) {
            Some(field) if field.ty == Type::Reference && field.to.as_deref() == Some(&to.name) => {
            }
            _ => out.push(format!(
                "{what} is `by` `{}`, which is no reference of it to `{}`",
                self.by, to.name
            )),
        }
        if self.columns.is_empty() {
            out.push(format!("{what} shows no `columns`"));
        }
        for column in &self.columns {
            let refused = match from.field(column) {
                None => Some("which it has not".to_owned()),
                Some(field) if matches!(field.ty, Type::File | Type::Files | Type::Json) => {
                    Some(format!("a {}, which a list cannot show", field.ty.name()))
                }
                Some(field) if field.ty == Type::Reference => {
                    Some("a reference, whose row a list of another's does not read".to_owned())
                }
                Some(field) if field.read.is_some() => {
                    Some("for some roles alone, which the list would show to others".to_owned())
                }
                Some(_) => None,
            };
            if let Some(refused) = refused {
                out.push(format!("{what} shows the field `{column}`, {refused}"));
            }
        }
        if self
            .most
            .is_some_and(|most| most == 0 || most > MOST_AT_ALL)
        {
            out.push(format!("{what} shows `most` rows, 1 to {MOST_AT_ALL}"));
        }
        out
    }
}
