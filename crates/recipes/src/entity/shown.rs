//! What a field's spec says of how it is called and shown: its label, its
//! values' labels, and the currency or the unit of a number. None of it is the
//! column's, and a field whose spec says none of it is called by its name and
//! shown as it is.

use crate::entity::spec::Field;
use crate::entity::spec::Type;
use crate::rules;

/// The spaces before a property of a field in the generated TypeScript.
const INDENT: usize = 8;

/// The longest label, which is one line of a table's header.
const LONGEST: usize = 60;

/// Whether `text` can be a label: letters, digits, spaces and the marks one
/// has, none of which ends a string in the generated code.
fn is_said(text: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || " -_./%&()+#,".contains(c);
    !text.trim().is_empty() && text.chars().count() <= LONGEST && text.chars().all(plain)
}

impl Field {
    /// What the field `name` is called.
    pub(crate) fn called(&self, name: &str) -> String {
        self.label.clone().unwrap_or_else(|| rules::sentence(name))
    }

    /// What its spec says of how it is shown, as properties of the generated
    /// field, laid out as the app's formatter does.
    pub(crate) fn shown(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(labels) = self.labels.as_ref().filter(|labels| !labels.is_empty()) {
            let held: Vec<String> = labels
                .iter()
                .map(|(value, label)| format!("{value}: '{label}'"))
                .collect();
            let line = format!("labels: {{ {} }},", held.join(", "));
            if INDENT + line.chars().count() <= rules::TS_WIDTH {
                out.push(line);
            } else {
                out.push("labels: {".to_owned());
                out.extend(held.iter().map(|one| format!("    {one},")));
                out.push("},".to_owned());
            }
        }
        for (key, text) in [("currency", &self.currency), ("unit", &self.unit)] {
            out.extend(text.as_ref().map(|text| format!("{key}: '{text}',")));
        }
        out
    }

    /// Why it cannot be called or shown so, each to follow ``field `<name>` ``.
    pub(crate) fn shown_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let labels = self.labels.iter().flatten();
        let texts = [("label", self.label.as_ref()), ("unit", self.unit.as_ref())]
            .into_iter()
            .filter_map(|(key, text)| text.map(|text| (key, text)))
            .chain(labels.clone().map(|(_, label)| ("labels", label)));
        for (key, text) in texts {
            if !is_said(text) {
                out.push(format!(
                    "has the `{key}` `{text}`, which is not letters, digits, spaces and \
                     `-_./%&()+#,`, {LONGEST} at most"
                ));
            }
        }
        if self.labels.is_some() && self.ty != Type::Enum {
            out.push(format!(
                "is a {}, and `labels` belongs to an enum",
                self.ty.name()
            ));
        }
        let values = self.values.as_deref().unwrap_or_default();
        for (value, _) in labels {
            if self.ty == Type::Enum && !values.contains(value) {
                out.push(format!(
                    "has a label for `{value}`, which is none of its `values`"
                ));
            }
        }
        let is_number = matches!(self.ty, Type::Int | Type::Bigint | Type::Decimal);
        for (key, given) in [
            ("currency", self.currency.is_some()),
            ("unit", self.unit.is_some()),
        ] {
            if given && !is_number {
                out.push(format!(
                    "is a {}, and `{key}` belongs to an int, a bigint or a decimal",
                    self.ty.name()
                ));
            }
        }
        if self.currency.is_some() && self.unit.is_some() {
            out.push("has a `currency` and a `unit`: a number is of one".to_owned());
        }
        if let Some(currency) = &self.currency {
            let is_code = currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase());
            if !is_code {
                out.push(format!(
                    "has the `currency` `{currency}`, which is no code of three capitals, as `USD`"
                ));
            }
        }
        out
    }
}
