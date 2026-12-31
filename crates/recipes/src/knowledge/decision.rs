//! What a spec decides on what the app already says: a `[[decision]]` names the
//! passages it rests on, the typed values it takes from them, and the scenarios
//! that hold it.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::Serialize;

use crate::entity;
use crate::knowledge::address::Address;
use crate::product;

/// What opens the name of a check in `holds`.
const CHECK: &str = "check:";

/// One decision of a spec.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Decision {
    /// Its name.
    pub(crate) id: String,
    /// How often it was made: a decision that is looked at again has the next number.
    pub(crate) revision: u32,
    /// What is decided, one line.
    pub(crate) says: String,
    /// What it does with what it rests on.
    pub(crate) because: Because,
    /// The addresses of the passages it rests on.
    #[serde(default)]
    pub(crate) from: Vec<String>,
    /// The typed values it takes from them.
    #[serde(default)]
    pub(crate) states: BTreeMap<String, toml::Value>,
    /// What shows it: `scenario:<capability>/<id>`, or `check:<name>`.
    #[serde(default)]
    pub(crate) holds: Vec<String>,
}

/// What a decision does with what it rests on.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Because {
    /// It stays as it is.
    Keeps,
    /// The change is of it.
    Changes,
    /// Whoever asked for the change said so, and no passage speaks of it.
    Asked,
    /// Nobody said so, and no passage speaks of it.
    Assumed,
    /// The app has no such thing.
    Absent,
    /// It does not bear on the change.
    Aside,
}

impl Because {
    /// Its name in a spec.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Keeps => "keeps",
            Self::Changes => "changes",
            Self::Asked => "asked",
            Self::Assumed => "assumed",
            Self::Absent => "absent",
            Self::Aside => "aside",
        }
    }

    /// Whether it settles what is to become of a passage it names.
    pub(crate) const fn settles(self) -> bool {
        matches!(
            self,
            Self::Keeps | Self::Changes | Self::Absent | Self::Aside
        )
    }
}

impl Decision {
    /// Its name with its revision: `deposit-floor@2`.
    pub(crate) fn place(&self) -> String {
        format!("{}@{}", self.id, self.revision)
    }

    /// The addresses it rests on. One that is none is refused as the spec is read.
    pub(crate) fn sources(&self) -> Vec<Address> {
        self.from
            .iter()
            .filter_map(|text| Address::parse(text).ok())
            .collect()
    }

    /// The scenarios that hold it, each its capability and its id.
    pub(crate) fn scenarios(&self) -> impl Iterator<Item = (&str, &str)> {
        self.holds
            .iter()
            .filter_map(|held| held.strip_prefix(product::SCENARIO)?.split_once('/'))
    }

    /// What in it is refused, one line each.
    fn problems(&self) -> Vec<String> {
        let id = &self.id;
        let mut out = Vec::new();
        if !product::is_kebab(id, 1) {
            out.push(format!(
                "`{id}` is not a decision's `id`: lower-case words joined by `-`"
            ));
        }
        if self.revision == 0 {
            out.push(format!(
                "the decision `{id}` has `revision` 0; the first is 1"
            ));
        }
        if !product::says(&self.says) {
            out.push(format!(
                "the decision `{id}` needs `says`, one line saying what is decided"
            ));
        }
        if self.from.is_empty() && self.because.settles() {
            out.push(format!(
                "the decision `{id}` {} what it does not name: `from` has the addresses that \
                 `ignibyte wf read` prints",
                self.because.name()
            ));
        }
        for text in &self.from {
            match Address::parse(text) {
                Ok(Address::Inventory | Address::Page(_)) => out.push(format!(
                    "the decision `{id}` rests on `{text}`, which is no passage; name one"
                )),
                Ok(_) => {}
                Err(reason) => out.push(format!("the decision `{id}`: {reason}")),
            }
        }
        for held in &self.holds {
            let scenario = held.strip_prefix(product::SCENARIO);
            let is_scenario = scenario.is_some_and(|name| name.contains('/'));
            if !is_scenario && !held.starts_with(CHECK) {
                out.push(format!(
                    "the decision `{id}` is held by `{held}`: it is \
                     `{}<capability>/<id>`, or `{CHECK}<name>` of a `[[requirement]]`",
                    product::SCENARIO
                ));
            }
        }
        out
    }

    /// It in a spec's file.
    pub(crate) fn text(&self) -> String {
        let mut out = format!(
            "\n[[decision]]\nid = {}\nrevision = {}\nsays = {}\nbecause = {}\n{}",
            entity::quote(&self.id),
            self.revision,
            entity::quote(&self.says),
            entity::quote(self.because.name()),
            entity::array("from", &self.from)
        );
        if !self.states.is_empty() {
            let states: Vec<String> = self
                .states
                .iter()
                .map(|(key, value)| format!("{key} = {}", written(value)))
                .collect();
            out.push_str(&format!("states = {{ {} }}\n", states.join(", ")));
        }
        out.push_str(&entity::array("holds", &self.holds));
        out
    }
}

/// `value` as a file has it.
pub(super) fn written(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => entity::quote(text),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => number.to_string(),
        toml::Value::Boolean(flag) => flag.to_string(),
        toml::Value::Datetime(moment) => moment.to_string(),
        toml::Value::Array(items) => {
            let items: Vec<String> = items.iter().map(written).collect();
            format!("[{}]", items.join(", "))
        }
        toml::Value::Table(table) => {
            let table = table.iter();
            let pairs: Vec<String> = table
                .map(|(key, value)| format!("{key} = {}", written(value)))
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
    }
}

/// What in `decisions` is refused, one line each.
pub(crate) fn problems(decisions: &[Decision]) -> Vec<String> {
    let mut out = Vec::new();
    let numbered = decisions.iter().enumerate();
    for (nth, one) in numbered {
        if decisions.iter().take(nth).any(|other| other.id == one.id) {
            out.push(format!("the decision `{}` is given twice", one.id));
        }
        out.extend(one.problems());
    }
    out
}
