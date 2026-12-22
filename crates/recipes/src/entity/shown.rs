//! What a field's spec says of how it is called and shown: its label, its
//! values' labels, and the currency or the unit of a number. None of it is the
//! column's, and a field whose spec says none of it is called by its name and
//! shown as it is.

use crate::entity::spec;
use crate::entity::spec::Field;
use crate::entity::spec::Type;
use crate::rules;

/// The longest label, which is one line of a table's header.
const LONGEST: usize = 60;

/// Whether `text` can be a label: letters, digits, spaces and the marks one
/// has, none of which ends a string in the generated code.
fn is_said(text: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || " -_./%&()+#,:".contains(c);
    !text.trim().is_empty() && text.chars().count() <= LONGEST && text.chars().all(plain)
}

impl Field {
    /// What the field `name` is called.
    pub(crate) fn called(&self, name: &str) -> String {
        self.label.clone().unwrap_or_else(|| rules::sentence(name))
    }

    /// What the value `value` of an `enum` is called.
    pub(crate) fn value_label(&self, value: &str) -> String {
        let label = self.labels.as_ref().and_then(|labels| labels.get(value));
        label.cloned().unwrap_or_else(|| rules::sentence(value))
    }

    /// What it holds, as a page's `Kind`: the Rust of the generated field. A
    /// reference is drawn by the field `shows` of the row at `relation`, and one
    /// that searches asks its crud's `/<table>/choices/<relation>`; a file is given
    /// back under the crud's `table`.
    pub(crate) fn kind(&self, relation: &str, shows: &str, table: &str) -> String {
        match self.ty {
            Type::String if self.email => "Kind::Email".to_owned(),
            Type::String | Type::Json => "Kind::Text".to_owned(),
            Type::Text => "Kind::Long".to_owned(),
            Type::Int | Type::Bigint => format!("Kind::Whole({})", self.counts()),
            Type::Decimal => format!("Kind::Decimal({})", self.counts()),
            Type::Bool => "Kind::Flag".to_owned(),
            Type::Date => "Kind::Day".to_owned(),
            Type::Time => "Kind::Time".to_owned(),
            Type::Datetime => "Kind::Moment".to_owned(),
            Type::Reference if self.searches() => format!(
                "Kind::Found {{ relation: {}, shows: {}, from: {} }}",
                spec::quote(relation),
                spec::quote(shows),
                spec::quote(&format!("/{table}/choices/{relation}"))
            ),
            Type::Reference => format!(
                "Kind::Row {{ relation: {}, shows: {} }}",
                spec::quote(relation),
                spec::quote(shows)
            ),
            Type::File | Type::Files => {
                let kinds = self.kinds.iter().flatten();
                let accept: Vec<String> = kinds.map(|kind| format!(".{kind}")).collect();
                format!(
                    "Kind::Files {{ address: {}, accept: {}, most: {} }}",
                    spec::quote(&format!("/{table}")),
                    spec::quote(&accept.join(",")),
                    self.most.unwrap_or(1)
                )
            }
            Type::Enum => {
                let values = self.values.iter().flatten().map(|value| {
                    let label = self.value_label(value);
                    format!("({}, {})", spec::quote(value), spec::quote(&label))
                });
                let values: Vec<String> = values.collect();
                format!("Kind::Choice(&[{}])", values.join(", "))
            }
        }
    }

    /// What a number of it counts, as a page's `Unit`.
    pub(crate) fn counts(&self) -> String {
        match (&self.currency, &self.unit) {
            (Some(code), _) => format!("Unit::Money({})", spec::quote(code)),
            (None, Some(unit)) => format!("Unit::Of({})", spec::quote(unit)),
            (None, None) => "Unit::Plain".to_owned(),
        }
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
                     `-_./%&()+#,:`, {LONGEST} at most"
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
