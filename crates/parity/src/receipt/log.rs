//! What a gate printed: whose delivery a feature's is, its lanes, the programs they ran with, the proofs it told of, and
//! the receipt it wrote. Every other line is a lane's own, and is passed over.

use std::collections::BTreeSet;
use std::fmt;

use super::FIRST;
use super::Scope;
use super::TOOLS;
use super::header;
use super::header::Header;
use crate::digest;
use crate::error::Error;
use crate::receipt;

/// The lane that proves the laws.
const PROOFS: &str = "proofs";

/// The lane that writes the receipt.
const RECEIPT: &str = "receipt";

/// What stands for a hash or a version that nobody knows.
pub(super) const UNRECORDED: &str = "unrecorded";

/// A lane that passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    /// Its name.
    pub name: String,
    /// How long it took, as the log says it.
    pub took: Option<String>,
}

/// A program the lanes ran with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// Its name.
    pub name: String,
    /// Its SHA-256, unless the gate could not find it.
    pub hash: Option<String>,
    /// The lanes of this gate that ran it: one that none did has no hash.
    pub lanes: Vec<String>,
    /// What it says of its version.
    pub version: String,
}

/// The line that names the receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seal {
    /// How wide the gate was.
    pub scope: Scope,
    /// The fingerprint of the tree.
    pub fingerprint: String,
    /// The commit it was laid on, or `none`.
    pub head: String,
    /// The SHA-256 of the receipt.
    pub receipt: String,
}

/// A gate's log.
#[derive(Debug, Default)]
pub struct Log {
    /// What a feature's gate says before its first lane. A full one says no such thing.
    pub header: Option<Header>,
    /// The lanes, each passed, in the order they ran.
    pub lanes: Vec<Lane>,
    /// The programs.
    pub tools: Vec<Tool>,
    /// The seal; a log from before it was printed has none.
    pub seal: Option<Seal>,
    /// Whether the first lane has begun.
    has_begun: bool,
    /// The lanes that were skipped.
    skipped: BTreeSet<String>,
    /// The proofs that held, as `<crate> <proof>`.
    pub proved: BTreeSet<String>,
    /// The proofs whose planted break was refused, in the same words.
    pub refused: BTreeSet<String>,
}

impl fmt::Display for Lane {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let took = self.took.as_deref().unwrap_or("time unrecorded");
        write!(f, "{}: {took}", self.name)
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.hash {
            Some(hash) => write!(
                f,
                "{}, {}, {hash}, ran in {}",
                self.name,
                self.version,
                self.lanes.join(", ")
            ),
            None => write!(f, "{} {UNRECORDED}", self.name),
        }
    }
}

impl Log {
    /// The gate that `text` is the log of.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when it is not of one gate that was green, whole.
    pub(super) fn read(text: &str) -> Result<Self, Error> {
        let mut log = Self::default();
        let mut took: Option<(String, String)> = None;
        let mut summary = None;
        for line in text.lines() {
            if summary.is_some() {
                if line.trim().is_empty() {
                    continue;
                }
                return receipt::refused(&format!(
                    "after the gate's summary comes `{line}`: a receipt is of one gate, whole"
                ));
            }
            log.has_begun |= line.starts_with("=== ") || line.starts_with("gate-result: ");
            if let Some(told) = line.strip_prefix(header::MARK) {
                if log.has_begun {
                    return receipt::refused(&format!(
                        "`{line}` stands among the lanes, and a feature's gate says it before \
                         the first: a receipt is of one gate"
                    ));
                }
                Header::take(&mut log.header, told)?;
            } else if let Some(told) = line.strip_prefix("gate-time: ") {
                took = told
                    .split_once(' ')
                    .map(|(lane, time)| (lane.to_owned(), time.to_owned()));
            } else if let Some(told) = line.strip_prefix("gate-result: ") {
                log.result(told, took.take())?;
            } else if let Some(told) = line.strip_prefix("gate-tool: ") {
                log.tool(told)?;
            } else if let Some(told) = line.strip_prefix("gate-seal: ") {
                if log.seal.is_some() {
                    return receipt::refused(
                        "the log names two receipts: a receipt is of one gate",
                    );
                }
                let seal = Seal::read(told)?;
                log.all_but_the_last(seal.scope, "the seal")?;
                log.seal = Some(seal);
            } else if let Some(told) = line.strip_prefix("gate-summary: ") {
                summary = Some(told.to_owned());
            } else if let Some((is_proved, proof)) = proof(line) {
                log.proof(is_proved, &proof)?;
            }
        }
        let Some(summary) = summary else {
            return receipt::refused("the log is cut short: it has no `gate-summary:`");
        };
        log.whole(&summary)?;
        log.begins()?;
        Ok(log)
    }

    /// Takes a lane's result, `told`, and the time told before it.
    fn result(&mut self, told: &str, took: Option<(String, String)>) -> Result<(), Error> {
        let (name, how) = told.split_once(' ').unwrap_or((told, ""));
        if let Some((lane, _)) = took.as_ref().filter(|(lane, _)| lane != name) {
            return receipt::refused(&format!(
                "the time of the lane `{lane}` stands before the result of `{name}`"
            ));
        }
        let is_told = self.lanes.iter().any(|lane| lane.name == name);
        if is_told || self.skipped.contains(name) {
            return receipt::refused(&format!(
                "the lane `{name}` is told twice: a receipt is of one gate"
            ));
        }
        if how.starts_with("skipped") {
            self.skipped.insert(name.to_owned());
            return Ok(());
        }
        if how != "passed" {
            return receipt::refused(&format!(
                "the lane `{name}` is red: this gate shows nothing"
            ));
        }
        self.lanes.push(Lane {
            name: name.to_owned(),
            took: took.map(|(_, time)| time),
        });
        Ok(())
    }

    /// Takes a proof's line, which stands in the lane `proofs` and nowhere else.
    fn proof(&mut self, is_proved: bool, name: &str) -> Result<(), Error> {
        let before = FIRST.iter().take_while(|lane| **lane != PROOFS);
        if !self
            .lanes
            .iter()
            .map(|lane| lane.name.as_str())
            .eq(before.copied())
        {
            return receipt::refused(&format!(
                "`{name}` is told outside the lane `{PROOFS}`, which alone runs a proof"
            ));
        }
        let told = if is_proved {
            &mut self.proved
        } else {
            &mut self.refused
        };
        if told.insert(name.to_owned()) {
            Ok(())
        } else {
            receipt::refused(&format!("the proof `{name}` is told twice"))
        }
    }

    /// Whether each lane of a `scope` gate but its last, the receipt's, has passed, and no
    /// more: where `what` stands.
    fn all_but_the_last(&self, scope: Scope, what: &str) -> Result<(), Error> {
        let mut wanted = scope.lanes();
        wanted.pop();
        let ran = self.lanes.iter().map(|lane| lane.name.as_str());
        if ran.eq(wanted.iter().copied()) {
            return Ok(());
        }
        let is_there = |lane: &&&str| self.lanes.iter().any(|one| one.name == **lane);
        let missing = wanted.iter().find(|lane| !is_there(lane));
        receipt::refused(&missing.map_or_else(
            || format!("{what} is not told where a {scope} gate tells it"),
            |lane| format!("the lane `{lane}` did not run, and a {scope} gate has it"),
        ))
    }

    /// Takes a program, `told`.
    fn tool(&mut self, told: &str) -> Result<(), Error> {
        let mut parts = told.splitn(4, ' ');
        let name = parts.next().unwrap_or_default().to_owned();
        let hash = parts.next().unwrap_or_default();
        let lanes: Vec<String> = parts
            .next()
            .map(|lanes| lanes.split(',').map(str::to_owned).collect())
            .unwrap_or_default();
        if self.seal.is_some() || self.lanes.iter().any(|lane| lane.name == RECEIPT) {
            return receipt::refused(&format!(
                "the program `{name}` is told after the receipt was written"
            ));
        }
        if !TOOLS.contains(&name.as_str()) {
            return receipt::refused(&format!("`{name}` is no program that a gate tells"));
        }
        if self.tools.iter().any(|tool| tool.name == name) {
            return receipt::refused(&format!("the program `{name}` is told twice"));
        }
        let is_known = digest::is_one(hash);
        if !is_known && hash != UNRECORDED || is_known == lanes.is_empty() {
            return receipt::refused(&format!(
                "`{told}` does not name a program by its hash and the lanes that ran it"
            ));
        }
        let ran = |lane: &String| self.lanes.iter().any(|one| one.name == *lane);
        if let Some(lane) = lanes.iter().find(|lane| !ran(lane)) {
            return receipt::refused(&format!(
                "the program `{name}` is told of the lane `{lane}`, which did not run"
            ));
        }
        self.tools.push(Tool {
            name,
            hash: is_known.then(|| hash.to_owned()),
            lanes,
            version: parts
                .next()
                .map(str::trim)
                .filter(|version| !version.is_empty())
                .unwrap_or(UNRECORDED)
                .to_owned(),
        });
        Ok(())
    }

    /// Whether it begins as a gate of its scope does: a feature's with its header, and any
    /// other, one that does not say its scope too, with none.
    fn begins(&self) -> Result<(), Error> {
        let scope = self.seal.as_ref().map_or(Scope::Full, |seal| seal.scope);
        match (scope, &self.header) {
            (Scope::Full, None) => Ok(()),
            (Scope::Feature, Some(header)) => header.cases().map(|_| ()),
            (Scope::Full, Some(_)) => receipt::refused(
                "the log begins with the `delivery:` lines of a feature's gate, and its lanes \
                 are a full one's: a receipt is of one gate",
            ),
            (Scope::Feature, None) => receipt::refused(
                "the log does not begin with the `delivery:` lines that a feature's gate says \
                 before its first lane, so its lanes are not shown to be of that gate",
            ),
        }
    }

    /// Whether the lanes are those of one scope, and as many as `summary` says.
    fn whole(&self, summary: &str) -> Result<(), Error> {
        let ran: Vec<&str> = self.lanes.iter().map(|lane| lane.name.as_str()).collect();
        // A log that does not say its scope is only ever read as one of every lane.
        let scope = self.seal.as_ref().map_or(Scope::Full, |seal| seal.scope);
        let wanted = scope.lanes();
        if let Some(missing) = wanted.iter().find(|lane| !ran.contains(lane)) {
            return receipt::refused(&format!(
                "the lane `{missing}` did not run, and a {scope} gate has it"
            ));
        }
        if ran != wanted {
            return receipt::refused(&format!(
                "the lanes are not those of a {scope} gate in their order: {}",
                ran.join(" ")
            ));
        }
        if summary == format!("green ({} passed)", ran.len()) {
            Ok(())
        } else {
            receipt::refused(&format!(
                "the log says `{summary}`, and tells {} lanes that passed",
                ran.len()
            ))
        }
    }
}

impl Seal {
    /// The seal `told`.
    fn read(told: &str) -> Result<Self, Error> {
        let parts: Vec<&str> = told.split(' ').collect();
        if let [scope, fingerprint, head, receipt] = parts.as_slice()
            && let Some(scope) = Scope::of(scope)
            && digest::is_one(fingerprint)
            && digest::is_one(receipt)
            && (digest::is_object(head) || *head == "none")
        {
            return Ok(Self {
                scope,
                fingerprint: (*fingerprint).to_owned(),
                head: (*head).to_owned(),
                receipt: (*receipt).to_owned(),
            });
        }
        receipt::refused(&format!("`gate-seal: {told}` is no seal"))
    }
}

/// The proof that `line` tells as `bin/proofs.sh` prints one, and whether it held or its
/// planted break was refused. Another line that begins alike is a lane's own words.
fn proof(line: &str) -> Option<(bool, String)> {
    let (is_proved, told) = match line.strip_prefix("proved   ") {
        Some(told) => (true, told),
        None => (false, line.strip_prefix("refused  ")?),
    };
    let name = told.split_once(':').map_or(told, |(name, _)| name);
    let (of, proof) = name.split_once(' ')?;
    let is_name = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_');
    ((of == "lean" || of.starts_with("crates/")) && proof.bytes().all(is_name))
        .then(|| (is_proved, name.to_owned()))
}
