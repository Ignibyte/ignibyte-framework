//! Where two runs differ. A digest is each engine's own, so it is compared by the order in
//! which a run first meets it: the same change of revision in both is no difference.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;

use rustal_wf::How;

use super::Exchange;
use super::Kind;
use super::UNRECORDED;

/// How two runs stand to each other. That nothing differs is no pass: somebody reviews it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared {
    /// Each difference: what is compared, the first run's, and the second's.
    pub differences: Vec<(String, String, String)>,
}

impl Compared {
    /// Whether nothing differs.
    #[must_use]
    pub fn is_same(&self) -> bool {
        self.differences.is_empty()
    }
}

impl fmt::Display for Compared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (what, one, other) in &self.differences {
            writeln!(f, "{what}: {one} | {other}")?;
        }
        if self.is_same() {
            writeln!(f, "no difference in what is compared; that is no pass")?;
        }
        Ok(())
    }
}

/// The digests of one kind in a run, numbered from 1 in the order it meets them.
#[derive(Debug, Default)]
struct Revisions<'run> {
    /// Each digest with its number.
    numbers: BTreeMap<&'run str, usize>,
}

impl<'run> Revisions<'run> {
    /// The number of `digest`, in words.
    fn number(&mut self, digest: Option<&'run str>) -> String {
        let Some(digest) = digest else {
            return "none".to_owned();
        };
        let next = self.numbers.len().saturating_add(1);
        self.numbers.entry(digest).or_insert(next).to_string()
    }
}

/// `evidence` with each link to a line by its kind alone, for the line is the engine's own.
/// A name that was kept back stays by its digest: another one is another name.
fn linked(evidence: &[String]) -> Vec<&str> {
    let kinds = ["seen:", "review:"];
    let bare = evidence.iter().map(|one| {
        let kind = kinds.into_iter().find(|kind| one.starts_with(kind));
        kind.unwrap_or(one)
    });
    bare.collect()
}

/// What a run comes to, each part under its name.
fn parts(exchange: &Exchange) -> BTreeMap<String, String> {
    let (mut trees, mut promises) = (Revisions::default(), Revisions::default());
    let mut out = BTreeMap::new();
    let moves = exchange
        .transitions
        .iter()
        .filter(|one| one.kind != Kind::Other);
    let steps = (1_usize..).zip(moves);
    for (at, one) in steps {
        let step = format!("step {at:03}");
        let phase = one.phase.map(|phase| format!(" {phase}"));
        let phase = phase.unwrap_or_default();
        out.insert(
            step.clone(),
            format!(
                "{}{phase}, attempt {}, then {}",
                one.kind, one.attempt, one.to
            ),
        );
        let tree = trees.number(one.tree.as_deref());
        let promise = promises.number(one.promise.as_deref());
        out.insert(
            format!("{step}, revision"),
            format!("tree {tree}, promise {promise}"),
        );
    }
    // Every line, for an engine tells more than its phases: who read, and who decided.
    let mut actors = Revisions::default();
    for one in &exchange.transitions {
        let actor = if one.actor == UNRECORDED {
            UNRECORDED.to_owned()
        } else {
            format!("actor {}", actors.number(Some(&one.actor)))
        };
        let evidence = linked(&one.evidence).join(", ");
        out.insert(
            format!("line {:04}", one.nth),
            format!("{} ({}) by {actor}: {evidence}", one.native, one.kind),
        );
    }
    let rounds = (1_usize..).zip(&exchange.observations);
    for (nth, one) in rounds {
        let name = format!("tests {nth:03}, attempt {}", one.attempt);
        let tried = one.tried.iter().map(|one| {
            let held = if one.held { "held" } else { "failed" };
            format!("{} {held}", one.name)
        });
        let tried: Vec<String> = tried.collect();
        let programs = one.programs.iter().map(|one| {
            let version = one.version.as_deref().unwrap_or(UNRECORDED);
            format!("{} {version}", one.name)
        });
        let programs: Vec<String> = programs.collect();
        let tree = trees.number(Some(&one.tree));
        out.insert(name.clone(), format!("tree {tree}: {}", tried.join(", ")));
        out.insert(format!("{name}, programs"), programs.join(", "));
    }
    let reviews = (1_usize..).zip(&exchange.reviews);
    let mut people = Revisions::default();
    for (nth, one) in reviews {
        let decision = match &one.decision {
            None => "nobody decided".to_owned(),
            Some(decision) => {
                let word = if decision.is_accepted {
                    "accepted"
                } else {
                    "refused"
                };
                let how = match decision.how {
                    How::Attested => "attested",
                    How::Scripted => "scripted",
                };
                let who = people.number(Some(&decision.by));
                format!("{word} by person {who}, {how}")
            }
        };
        out.insert(
            format!("review {nth:03}"),
            format!("of attempt {}, {decision}", one.sight.attempt),
        );
    }
    let seal = &exchange.seal;
    out.insert("end".to_owned(), seal.state.to_string());
    out.insert(
        "phases that name nothing".to_owned(),
        seal.unnamed.len().to_string(),
    );
    let tests = if seal.tests == UNRECORDED {
        UNRECORDED
    } else {
        "linked"
    };
    out.insert("tests at the end".to_owned(), tests.to_owned());
    out.insert("inspection".to_owned(), seal.inspection.to_string());
    out.insert("independence".to_owned(), seal.independence.clone());
    out
}

/// Where `one` and `other` differ, in each part that either has.
#[must_use]
pub fn compare(one: &Exchange, other: &Exchange) -> Compared {
    let (one, other) = (parts(one), parts(other));
    let names: BTreeSet<&String> = one.keys().chain(other.keys()).collect();
    let absent = || "not there".to_owned();
    let differences = names.into_iter().filter_map(|name| {
        let (one, other) = (one.get(name), other.get(name));
        (one != other).then(|| {
            (
                name.clone(),
                one.cloned().unwrap_or_else(absent),
                other.cloned().unwrap_or_else(absent),
            )
        })
    });
    Compared {
        differences: differences.collect(),
    }
}
