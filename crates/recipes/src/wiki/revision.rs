//! The wiki's revision, `docs/wiki/revision.jsonl`: each rule and each scenario of the
//! product with the lines that say it and the tests that showed it, on one tree. What is
//! held is that the steps passed in the model's order, and that the spec has each value of
//! its cases. That a row was saved or refused is for the spec's own steps to look at.
//!
//! It holds no time and no machine's path, so one commit gives the same bytes. The wall
//! makes it again of commits an older `ignibyte` made, so [`FORMAT`] never changes what it
//! writes: another way of telling it is another format, beside this one.

use std::collections::BTreeMap;
use std::path::Path;

use rustal_wf::Run;
use rustal_wf::Standing;
use rustal_wf::Tried;
use serde::Serialize;

use crate::engine;
use crate::error::Error;
use crate::knowledge;
use crate::knowledge::Address;
use crate::knowledge::Found;
use crate::knowledge::Passage;
use crate::knowledge::Tree;
use crate::product::Capability;
use crate::product::Case;
use crate::product::Rule;
use crate::product::SCENARIO;
use crate::product::Scenario;
use crate::scenarios;
use crate::wiki::hold;
use crate::workflow;
use crate::workflow::seen;
use crate::workflow::store;

/// The format's name.
const FORMAT: &str = "ignibyte.wiki/1";

/// One line of the file.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Line<'model> {
    /// What the rest is of.
    Revision {
        /// [`FORMAT`].
        format: &'static str,
        /// The digest of the app's tree.
        tree: &'model str,
        /// The file of the tests that showed it.
        seen: &'model str,
        /// The hash of their line there.
        line: &'model str,
    },
    /// Lines of the app, as they are.
    Source {
        /// Their address.
        address: &'model str,
        /// Where they stand.
        place: &'model str,
        /// Their digest.
        hash: String,
        /// The lines.
        text: &'model str,
    },
    /// A scenario that was run, and passed.
    Scenario {
        /// Its name.
        name: &'model str,
        /// The file that says how it is run.
        spec: &'model str,
        /// The digest of that file.
        hash: String,
        /// What was done and seen, in order.
        steps: &'model [String],
        /// The values it tries.
        cases: &'model [Case],
    },
    /// A rule the product keeps.
    Rule {
        /// Its name.
        name: &'model str,
        /// The rule.
        says: &'model str,
        /// The scenario that shows it.
        scenario: &'model str,
        /// The fields whose values that scenario tries, by their addresses.
        fields: Vec<String>,
    },
}

/// The tests that showed a tree.
#[derive(Debug)]
pub(crate) struct Shown {
    /// The file they are kept in.
    pub(crate) seen: String,
    /// The hash of their line there.
    pub(crate) line: String,
    /// What they tried.
    tried: Vec<Tried>,
}

/// The product as the app's files tell it, with the lines that say each thing.
#[derive(Debug)]
pub(crate) struct Model {
    /// The capabilities, by name.
    pub(crate) capabilities: Vec<Capability>,
    /// The rules, by name.
    pub(crate) rules: Vec<Rule>,
    /// The lines, by address.
    sources: BTreeMap<String, Passage>,
}

/// A revision.
#[derive(Debug)]
pub(crate) struct Revision {
    /// The product.
    pub(crate) model: Model,
    /// The tests that showed it.
    pub(crate) shown: Shown,
    /// The file's text.
    pub(crate) text: String,
    /// Its digest, which is what it is called.
    pub(crate) id: String,
    /// The digest of the line of each scenario, by the scenario's name.
    pub(crate) told: BTreeMap<String, String>,
}

impl Model {
    /// The product of the app in `folder`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] naming each thing that is cited and is not there, and
    /// [`Error::Specs`] when a file of the model is refused.
    pub(crate) fn new(folder: &Path) -> Result<Self, Error> {
        let tree = Tree::new(folder);
        let own = tree.capabilities()?.into_iter();
        let mut capabilities: Vec<Capability> = own.map(|(_, one)| one).collect();
        capabilities.sort_by(|one, other| one.name.cmp(&other.name));
        let mut rules: Vec<Rule> = tree.rules()?.into_iter().map(|(_, one)| one).collect();
        rules.sort_by(|one, other| one.name.cmp(&other.name));
        // Each address, with what cites it.
        let mut cited: Vec<(Address, String)> = Vec::new();
        for rule in &rules {
            let by = format!("the rule `{}`", rule.name);
            cited.push((Address::Rule(rule.name.clone()), by.clone()));
            let shown = rule.held_by.strip_prefix(SCENARIO).unwrap_or_default();
            let (capability, id) = shown.split_once('/').unwrap_or_default();
            cited.push((Address::Scenario(capability.to_owned(), id.to_owned()), by));
        }
        for (capability, scenario) in every(&capabilities) {
            let by = format!("the scenario `{}/{}`", capability.name, scenario.id);
            cited.push((
                Address::Scenario(capability.name.clone(), scenario.id.clone()),
                by.clone(),
            ));
            let fields = scenario.cases.iter().map(|case| address(&case.field));
            cited.extend(fields.map(|field| (field, by.clone())));
        }
        let mut sources = BTreeMap::new();
        let mut missing = Vec::new();
        for (address, by) in cited {
            let name = address.to_string();
            if sources.contains_key(&name) {
                continue;
            }
            match tree.find(&address)? {
                Found::Here(passage) => {
                    sources.insert(name, passage);
                }
                Found::Absent(_) => {
                    missing.push(format!("missing `{name}`, which {by} rests on"));
                }
            }
        }
        if !missing.is_empty() {
            return Err(Error::Refused(missing.join("\n  ")));
        }
        Ok(Self {
            capabilities,
            rules,
            sources,
        })
    }

    /// The scenario `name`, `<capability>/<id>`.
    pub(crate) fn scenario(&self, name: &str) -> Option<&Scenario> {
        let mut every = every(&self.capabilities);
        every
            .find(|(capability, one)| name == format!("{}/{}", capability.name, one.id))
            .map(|(_, one)| one)
    }

    /// The lines at `address`.
    pub(crate) fn source(&self, address: &str) -> Option<&Passage> {
        self.sources.get(address)
    }

    /// What `text`, a revision of an earlier moment, cites that is elsewhere or otherwise
    /// now, one line each.
    pub(crate) fn moved(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let numbered = (1_usize..).zip(text.lines());
        let lines = numbered.filter_map(|(at, line)| {
            Some((at, serde_json::from_str::<serde_json::Value>(line).ok()?))
        });
        // `text` is a file on disk, and what is said here is kept in a run's record: an address
        // is named once the product has it, and else by its line.
        for (at, line) in lines {
            let word = |key: &str| line.get(key).and_then(serde_json::Value::as_str);
            let (Some("source"), Some(address), Some(place), Some(hash)) =
                (word("kind"), word("address"), word("place"), word("hash"))
            else {
                continue;
            };
            match self.source(address) {
                None => out.push(format!(
                    "what line {at} of {FILE} names is cited no more",
                    FILE = hold::FILE
                )),
                Some(now) if now.hash() != hash => {
                    out.push(format!("`{address}` says otherwise now, at {}", now.place));
                }
                Some(now) if now.place != place => {
                    out.push(format!(
                        "`{address}` was elsewhere, and is at {}",
                        now.place
                    ));
                }
                Some(_) => {}
            }
        }
        out
    }
}

impl Shown {
    /// The tests that show the tree `tree` of the app in `folder`: the round that a run's
    /// own pass of test names, in the attempt that run is in. Of several runs that stand so,
    /// the last counts. While a run is open and tested this very tree, it alone does: what it
    /// has not settled is not covered by an older pass.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when there are none, saying what there is instead, and naming each
    /// run that passed on this tree whose round is gone or another.
    pub(crate) fn new(folder: &Path, tree: &str) -> Result<Self, Error> {
        let mut stood = Vec::new();
        let mut kept = false;
        let mut pending = None;
        for name in engine::stems(&folder.join(store::RUNS), seen::SUFFIX)? {
            kept = true;
            let log = store::load(folder, &name)?;
            let round = workflow::stood(folder, &log)?.filter(|(_, _, one)| one.tree == tree);
            let is_open = matches!(log.run().map(Run::standing), Some(Standing::At(_)));
            if round.is_none() && is_open {
                let chain = seen::load(folder, &name)?;
                if chain.events().iter().any(|(_, one)| one.tree == tree) {
                    pending = Some(name.clone());
                }
            }
            stood.extend(round.map(|(at, line, one)| ((is_open, at, name), line, one)));
        }
        let why = if let Some(name) = pending {
            format!("the open run `{name}` tested this very tree, and has not passed on it")
        } else if let Some(((_, _, name), line, round)) = stood
            .into_iter()
            .max_by(|(one, ..), (other, ..)| one.cmp(other))
        {
            return Ok(Self {
                seen: seen::path(&name),
                line,
                tried: round.tried,
            });
        } else if kept {
            "no run that stands passed its tests on this very tree".to_owned()
        } else {
            "no run kept what its tests saw".to_owned()
        };
        let mut reasons = vec![format!(
            "unobserved: {why}; `ignibyte wf pass` runs them at `test`"
        )];
        let unfounded = workflow::unfounded(folder, tree)?;
        reasons.extend(unfounded.iter().map(|one| format!("unobserved: {one}")));
        Err(Error::Refused(reasons.join("\n  ")))
    }

    /// What was seen of the scenario `name`.
    fn of(&self, name: &str) -> Option<&Tried> {
        let name = format!("{SCENARIO}{name}");
        self.tried.iter().find(|one| one.name == name)
    }
}

impl Revision {
    /// The revision of the app in `folder`, whose tree is `tree`.
    ///
    /// # Errors
    ///
    /// What [`Model::new`] and [`Shown::new`] return, and [`Error::Refused`] naming each
    /// scenario that the tests did not try as it is.
    pub(crate) fn new(folder: &Path, tree: &str) -> Result<Self, Error> {
        Self::shown(folder, tree, Model::new(folder)?)
    }

    /// The revision of `model`, the product of the app in `folder`, whose tree is `tree`.
    ///
    /// # Errors
    ///
    /// What [`Self::new`] returns.
    pub(crate) fn shown(folder: &Path, tree: &str, model: Model) -> Result<Self, Error> {
        let shown = Shown::new(folder, tree)?;
        let mut lines = vec![Line::Revision {
            format: FORMAT,
            tree,
            seen: &shown.seen,
            line: &shown.line,
        }];
        lines.extend(model.sources.iter().map(|(address, passage)| Line::Source {
            address,
            place: &passage.place,
            hash: passage.hash(),
            text: &passage.text,
        }));
        let mut names = Vec::new();
        for (capability, scenario) in every(&model.capabilities) {
            let spec = scenarios::path(&capability.name, &scenario.id);
            names.push((
                format!("{}/{}", capability.name, scenario.id),
                spec,
                scenario,
            ));
        }
        let mut unseen = Vec::new();
        for (name, spec, scenario) in &names {
            let text = engine::read(&folder.join(spec))?.unwrap_or_default();
            let hash = rustal_wf::digest(&text);
            let Some(tried) = shown
                .of(name)
                .filter(|one| one.source.as_ref() == Some(&hash))
            else {
                unseen.push(format!(
                    "unobserved: the tests did not try `{name}` as {spec} has it"
                ));
                continue;
            };
            let ends = (vec![&scenario.starts], vec![&scenario.outcome]);
            let told: Vec<&String> = [ends.0, scenario.steps.iter().collect(), ends.1].concat();
            let mut runs = tried.steps.windows(told.len());
            if !runs.any(|run| run.iter().eq(told.iter().copied())) {
                unseen.push(format!(
                    "unobserved: the tests of `{name}` did not do its steps in the order the model \
                     has them"
                ));
                continue;
            }
            let idle = knowledge::idle(text, scenario);
            if !idle.is_empty() {
                let idle: Vec<&str> = idle.iter().map(|case| case.value.as_str()).collect();
                unseen.push(format!(
                    "unobserved: no step of {spec} has {}, which the cases of `{name}` say it tries",
                    idle.join(", ")
                ));
                continue;
            }
            lines.push(Line::Scenario {
                name,
                spec,
                hash,
                steps: &tried.steps,
                cases: &scenario.cases,
            });
        }
        if !unseen.is_empty() {
            return Err(Error::Refused(unseen.join("\n  ")));
        }
        for rule in &model.rules {
            let scenario = rule.held_by.strip_prefix(SCENARIO).unwrap_or_default();
            lines.push(Line::Rule {
                name: &rule.name,
                says: &rule.says,
                scenario,
                fields: fields(model.scenario(scenario)),
            });
        }
        let mut text = String::new();
        let mut told = BTreeMap::new();
        for one in &lines {
            let line = serde_json::to_string(one)
                .map_err(|error| Error::Recipe(format!("the wiki's revision: {error}")))?;
            if let Line::Scenario { name, .. } = one {
                told.insert((*name).to_owned(), rustal_wf::digest(&line));
            }
            text.push_str(&line);
            text.push('\n');
        }
        let id = rustal_wf::digest(&text);
        Ok(Self {
            model,
            shown,
            text,
            id,
            told,
        })
    }
}

/// Each scenario of `capabilities`, with whose it is.
fn every(capabilities: &[Capability]) -> impl Iterator<Item = (&Capability, &Scenario)> {
    capabilities
        .iter()
        .flat_map(|one| one.scenarios.iter().map(move |scenario| (one, scenario)))
}

/// The address of `field`, `<Entity>/<field>`.
fn address(field: &str) -> Address {
    let (entity, name) = field.split_once('/').unwrap_or((field, ""));
    Address::Field(entity.to_owned(), name.to_owned())
}

/// The addresses of the fields whose values `scenario` tries, each once.
pub(crate) fn fields(scenario: Option<&Scenario>) -> Vec<String> {
    let cases = scenario.map(|one| one.cases.as_slice()).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for case in cases {
        let address = address(&case.field).to_string();
        if !out.contains(&address) {
            out.push(address);
        }
    }
    out
}
