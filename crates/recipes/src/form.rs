//! The `form` recipe: `ignibyte make:form <Name>` gives the app a page with
//! a form of its own fields, which are no entity's. The form is the
//! `[form.fields]` table of the page's spec, so its path, its link and who may
//! open it are the page's. What the form posts and its fields are generated;
//! the handlers and the page's spec are seams.

use serde::Deserialize;
use serde::Serialize;

use crate::crud;
use crate::crud::Input;
use crate::entity;
use crate::entity::Enumeration;
use crate::entity::Field;
use crate::entity::Needs;
use crate::entity::Spec;
use crate::entity::Type;
use crate::page::Page;
use crate::part;

/// The `[form]` table of a page's spec.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Form {
    /// The fields, in the form's order, as an entity's spec writes them.
    #[serde(deserialize_with = "entity::fields")]
    fields: Vec<(String, Field)>,
}

/// What the recipe's templates are given.
#[derive(Debug, Serialize)]
pub(crate) struct View<'page> {
    /// The page.
    #[serde(flatten)]
    page: &'page Page,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The enums the fields need.
    enums: Vec<Enumeration>,
    /// What the rules of its fields need beside Laravel's.
    needs: Needs,
    /// The fields.
    fields: Vec<Input>,
    /// Whether one of them is a number.
    units: bool,
}

impl Form {
    /// The form `make:form`'s `--field` `lines` describe.
    ///
    /// # Errors
    ///
    /// One line for each that is not a field.
    pub(crate) fn from_lines(lines: &[String]) -> Result<Self, Vec<String>> {
        let (fields, problems) = entity::field_lines(lines);
        if problems.is_empty() {
            Ok(Self { fields })
        } else {
            Err(problems)
        }
    }

    /// The form's fields as those of an entity named `name`, whose rules
    /// for a field are a form's too.
    fn spec(&self, name: &str) -> Spec {
        Spec {
            name: name.to_owned(),
            table: "forms".to_owned(),
            about: None,
            owner: None,
            access: None,
            list: None,
            icon: None,
            group: None,
            nav: true,
            example: None,
            fields: self.fields.clone(),
            guards: Vec::new(),
            indexes: Vec::new(),
        }
    }

    /// What in the form of the page `name` is refused, one line each.
    pub(crate) fn problems(&self, name: &str) -> Vec<String> {
        let mut out = self.spec(name).problems();
        let unposted = self.fields.iter().filter(|(_, field)| !field.is_posted());
        out.extend(unposted.map(|(field, _)| {
            format!("field `{field}` is set by the app, and a form has the fields it posts alone")
        }));
        let for_some = self.fields.iter().filter(|(_, field)| field.read.is_some());
        out.extend(for_some.map(|(field, _)| {
            format!("field `{field}` says who may `read` it, and whoever opens a form fills all of it in")
        }));
        for (field, given) in &self.fields {
            let reason = match given.ty {
                Type::Reference => "its choices are an entity's rows; `ignibyte make:crud` has one",
                Type::Json => "a form has no control for one",
                _ => continue,
            };
            out.push(format!(
                "field `{field}` is a `{}`, which a form cannot take: {reason}",
                given.ty.name()
            ));
        }
        out
    }

    /// A line for each field that names a check that is none of `checks`.
    pub(crate) fn unchecked(&self, checks: &[String]) -> Vec<String> {
        part::unchecked(&self.fields, checks)
    }

    /// The table's text, as `make:form` writes it.
    pub(crate) fn text(&self) -> String {
        format!("\n[form.fields]\n{}", entity::fields_text(&self.fields))
    }

    /// What the templates are given for the form of `page`.
    pub(crate) fn view<'page>(&self, page: &'page Page) -> View<'page> {
        let spec = self.spec(&page.name);
        let mut uses: Vec<String> = self
            .fields
            .iter()
            .flat_map(|(_, field)| crud::used(field.ty).into_iter().chain(field.rule_use()))
            .map(str::to_owned)
            .collect();
        let enums: Vec<Enumeration> = self
            .fields
            .iter()
            .filter(|(_, field)| field.ty == Type::Enum)
            .map(|(name, field)| entity::enumeration(&spec, name, field))
            .collect();
        if !enums.is_empty() {
            uses.push("use laravel::Enum;".to_owned());
            uses.push("use serde::{Deserialize, Serialize};".to_owned());
        }
        uses.sort();
        uses.dedup();
        let fields: Vec<Input> = self
            .fields
            .iter()
            .map(|(name, field)| crud::input(&spec, name, field, None))
            .collect();
        View {
            page,
            uses,
            enums,
            needs: Needs::of(&self.fields),
            units: fields.iter().any(Input::is_number),
            fields,
        }
    }
}
