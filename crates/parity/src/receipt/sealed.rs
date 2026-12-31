//! What a receipt says beside its seal: whose it is, and by which named checks. Its form is
//! `bin/delivery.py`'s, which refuses more; here it is only read.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;

use jiff::Timestamp;

use super::Scope;
use crate::digest;
use crate::error::Error;
use crate::receipt;

/// The lines each receipt has, once.
const ONCE: [&str; 5] = ["fingerprint", "head", "written", "scope", "lanes"];

/// The lines a feature's has beside them, once.
const FEATURE: [&str; 3] = ["tickets", "section", "plan"];

/// The lines a feature's has as often as there are such.
const MANY: [&str; 3] = ["case", "result", "ran"];

/// A receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    /// How wide the gate was.
    pub scope: Scope,
    /// The fingerprint of the tree.
    pub fingerprint: String,
    /// The commit it was laid on, or `none`.
    pub head: String,
    /// When it was written.
    pub written: String,
    /// The tickets of a feature's.
    pub tickets: Option<String>,
    /// The section of the roadmap a feature's is of.
    pub section: Option<String>,
    /// The cases a feature's ran, in their order.
    pub cases: Vec<String>,
    /// Each named check a feature's stands on: a requirement, a check, and its evidence.
    pub results: Vec<String>,
}

impl Sealed {
    /// The receipt `text`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when a line is none of a receipt's, is missing or is there twice;
    /// when a value has not its form; when its lanes are not its scope's; and when the checks
    /// a feature's names, what each ran on and its tickets do not belong together.
    pub(super) fn read(text: &str) -> Result<Self, Error> {
        let mut lines: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for line in text.lines() {
            let (name, value) = line.split_once(' ').unwrap_or((line, ""));
            lines.entry(name).or_default().push(value);
        }
        let one = |name: &str| match lines.get(name).map(Vec::as_slice) {
            Some([value]) if !value.is_empty() => Ok((*value).to_owned()),
            _ => receipt::refused(&format!("the receipt does not say one `{name}`")),
        };
        let word = one("scope")?;
        let Some(scope) = Scope::of(&word) else {
            return receipt::refused(&format!("`{word}` is no scope of a gate"));
        };
        let is_feature = scope == Scope::Feature;
        let is_known = |name: &str| {
            ONCE.contains(&name) || is_feature && (FEATURE.contains(&name) || MANY.contains(&name))
        };
        if let Some(name) = lines.keys().find(|name| !is_known(name)) {
            return receipt::refused(&format!("a {scope} receipt has no line `{name}`"));
        }
        if one("lanes")? != scope.lanes().join(" ") {
            return receipt::refused(&format!(
                "the receipt has not the lanes of a {scope} gate, which it says it is"
            ));
        }
        let (fingerprint, head, written) = (one("fingerprint")?, one("head")?, one("written")?);
        let is_moment = written.ends_with('Z') && written.parse::<Timestamp>().is_ok();
        let forms = [
            ("fingerprint", digest::is_one(&fingerprint)),
            ("head", digest::is_object(&head) || head == "none"),
            ("written", is_moment),
        ];
        if let Some((name, _)) = forms.iter().find(|(_, is_one)| !is_one) {
            return receipt::refused(&format!("the receipt's `{name}` is none"));
        }
        let many = |name: &str| -> Vec<String> {
            let told = lines.get(name).into_iter().flatten();
            told.map(|value| (*value).to_owned()).collect()
        };
        let results = many("result");
        if is_feature {
            let (section, plan) = (one("section")?, one("plan")?);
            if !is_section(&section) || !digest::is_one(&plan) {
                return receipt::refused("the receipt's `section` or `plan` is none");
            }
            named(&one("tickets")?, &results, &many("ran"))?;
        }
        Ok(Self {
            scope,
            fingerprint,
            head,
            written,
            tickets: is_feature.then(|| one("tickets")).transpose()?,
            section: is_feature.then(|| one("section")).transpose()?,
            cases: many("case"),
            results,
        })
    }
}

/// Holds the checks a feature's receipt names to each other: each of its `results` is of one
/// of its `tickets`, each ticket has one, and `ran` tells once of each check that a result
/// stands on, and of no other. One check may stand for several requirements.
fn named(tickets: &str, results: &[String], ran: &[String]) -> Result<(), Error> {
    let Some(numbers) = numbers(tickets) else {
        return receipt::refused(&format!("`{tickets}` does not name each ticket once"));
    };
    let (mut told, mut checks, mut covered) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for result in results {
        let parts: Vec<&str> = result.split(' ').collect();
        let [requirement, check, evidence] = parts.as_slice() else {
            return receipt::refused(&format!("`result {result}` is no result"));
        };
        let (Some(of), Some(by)) = (ticket(requirement, "REQ-"), ticket(check, "V-")) else {
            return receipt::refused(&format!("`result {result}` is no result"));
        };
        if !digest::is_one(evidence) {
            return receipt::refused(&format!("`result {result}` names no evidence by its hash"));
        }
        if !numbers.contains(of) || !numbers.contains(by) {
            return receipt::refused(&format!("`{requirement} {check}` is of no ticket it names"));
        }
        if !told.insert((*requirement, *check)) {
            return receipt::refused(&format!("the receipt has `{requirement} {check}` twice"));
        }
        checks.insert(*check);
        covered.insert(of);
    }
    if let Some(number) = numbers.iter().find(|one| !covered.contains(*one)) {
        return receipt::refused(&format!("the receipt names no check of TICKET-{number}"));
    }
    let mut contents = BTreeSet::new();
    for one in ran {
        let parts: Vec<&str> = one.split(' ').collect();
        let is_one = |check: &str| ticket(check, "V-").is_some();
        match parts.as_slice() {
            [check, content, why]
                if is_one(check) && digest::is_one(content) && digest::is_one(why) =>
            {
                if !contents.insert(*check) {
                    return receipt::refused(&format!(
                        "the receipt tells twice what `{check}` ran on"
                    ));
                }
            }
            _ => return receipt::refused(&format!("`ran {one}` does not say what a check ran on")),
        }
    }
    match checks.symmetric_difference(&contents).next() {
        Some(check) if checks.contains(check) => {
            receipt::refused(&format!("nothing says what content `{check}` ran on"))
        }
        Some(check) => receipt::refused(&format!("`{check}` ran, and no result stands on it")),
        None => Ok(()),
    }
}

/// The number of the ticket that `name`, as `901/V-1`, is of, when it is a `kind`.
fn ticket<'name>(name: &'name str, kind: &str) -> Option<&'name str> {
    let (of, rest) = name.split_once('/')?;
    (is_number(of) && is_number(rest.strip_prefix(kind)?)).then_some(of)
}

/// The numbers of the tickets that `text` names, `TICKET-<n>, …`, when it names each once.
pub(super) fn numbers(text: &str) -> Option<BTreeSet<&str>> {
    let mut numbers = BTreeSet::new();
    for ticket in text.split(", ") {
        let number = ticket
            .strip_prefix("TICKET-")
            .filter(|one| is_number(one))?;
        if !numbers.insert(number) {
            return None;
        }
    }
    Some(numbers)
}

/// Whether `text` names a section of the roadmap.
pub(super) fn is_section(text: &str) -> bool {
    text.strip_prefix("PAR-").is_some_and(is_number)
}

/// Whether `text` is digits alone.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

impl fmt::Display for Sealed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "written: {}", self.written)?;
        if let Some(tickets) = &self.tickets {
            writeln!(f, "of: {tickets}, and of no other delivery")?;
        }
        for case in &self.cases {
            writeln!(f, "case: {case}")?;
        }
        for result in &self.results {
            writeln!(f, "check: {result}")?;
        }
        Ok(())
    }
}
