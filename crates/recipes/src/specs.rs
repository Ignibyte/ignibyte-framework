//! The `spec` recipe: what one change to the app ships, as a record a
//! program reads. The spec, `specs/<name>.spec.toml`, names the
//! capabilities the change is for; what they promise is read from the
//! product model. The two together are the record, `specs/<name>.spec.jsonl`,
//! which is generated and carries the hash of its content.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rustal_wf::Area;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog;
use crate::check;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;
use crate::knowledge;
use crate::knowledge::Because;
use crate::knowledge::Decision;
use crate::knowledge::Plan;
use crate::product;
use crate::product::Case;
use crate::product::Model;
use crate::questions::Answers;
use crate::questions::Told;
use crate::record;
use crate::record::Record;
use crate::render;

/// The folder of the specs.
const SPECS: &str = "specs";

/// What a spec's file name ends in.
const SUFFIX: &str = ".spec.toml";

/// The record's schema.
const SCHEMA: &str = "ignibyte.spec/1";

/// What opens the name of a check in a requirement's `held_by`.
const CHECK: &str = "check:";

/// What opens the record's hash, in its first line.
const HASHED: &str = "\"hash\":\"";

/// What a decision's line in the record begins with.
const DECIDED: &str = "{\"kind\":\"decision\"";

/// How a question is answered.
pub(crate) const ANSWERING: &str = "`by = \"request\"` is what whoever asked for the change said, \
                                    and `by = \"assumed\"` what you chose";

/// What one change to the app ships.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    /// Its name, words joined by `-`.
    name: String,
    /// Whether the change is under way.
    state: State,
    /// One line saying what it ships.
    intent: String,
    /// The capabilities it is for.
    #[serde(default)]
    capabilities: Vec<String>,
    /// The commands it makes its parts with, without `ignibyte`.
    #[serde(default)]
    recipes: Vec<String>,
    /// What it leaves out, one line each.
    #[serde(default)]
    out: Vec<String>,
    /// The files that measure the app which it means to change.
    #[serde(default)]
    rulers: Vec<String>,
    /// Whether somebody is to look at the change before it completes.
    #[serde(default)]
    review: bool,
    /// What it answers of who sees it, who changes it and the rest.
    #[serde(default)]
    answers: Answers,
    /// What it must do beside its capabilities' scenarios.
    #[serde(default, rename = "requirement")]
    requirements: Vec<Extra>,
    /// What it decides on what the app already says.
    #[serde(default, rename = "decision")]
    decisions: Vec<Decision>,
}

/// Whether a change is under way.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    /// It is: the record follows the spec and the model.
    Open,
    /// It shipped: the record stays as it was then, whatever the model
    /// becomes.
    Done,
}

impl State {
    /// Its name in the spec.
    const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Done => "done",
        }
    }
}

/// A requirement no scenario shows.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Extra {
    /// Its name.
    id: String,
    /// The trigger.
    when: String,
    /// What the app then does.
    shall: String,
    /// The check of `ignibyte check` that holds it: `check:data`.
    held_by: String,
}

/// One line of the record.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Line<'of> {
    /// The first: the spec's own fields.
    Spec {
        /// [`SCHEMA`].
        schema: &'static str,
        /// The spec's name.
        name: &'of str,
        /// What it ships.
        intent: &'of str,
        /// The capabilities it is for.
        capabilities: &'of [String],
        /// The commands it runs.
        recipes: &'of [String],
        /// What it leaves out.
        out: &'of [String],
        /// The files that measure the app which it changes.
        #[serde(skip_serializing_if = "<[String]>::is_empty")]
        rulers: &'of [String],
        /// Whether somebody is to look at it. One that does not ask keeps the record it had.
        #[serde(skip_serializing_if = "Option::is_none")]
        review: Option<bool>,
        /// What it answers.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        answers: Vec<Told<'of>>,
    },
    /// What it decides on what the app already says.
    Decision {
        /// Its name.
        id: &'of str,
        /// How often it was made.
        revision: u32,
        /// What is decided.
        says: &'of str,
        /// What it does with what it rests on.
        because: Because,
        /// The addresses it rests on.
        from: &'of [String],
        /// The typed values it takes from them.
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        states: &'of BTreeMap<String, toml::Value>,
        /// What shows it.
        #[serde(skip_serializing_if = "<[String]>::is_empty")]
        holds: &'of [String],
    },
    /// A capability, as the model has it.
    Capability {
        /// Its name.
        name: &'of str,
        /// What of the app it uses.
        uses: &'of [String],
    },
    /// A rule a capability keeps.
    Rule {
        /// Its name.
        name: &'of str,
        /// The rule.
        says: &'of str,
        /// The scenario that shows it.
        held_by: &'of str,
    },
    /// What the change must do.
    Requirement {
        /// Its name: a scenario's is `<capability>/<id>`.
        id: String,
        /// Where it starts, or its trigger.
        when: &'of str,
        /// What is then done, in order.
        #[serde(skip_serializing_if = "<[String]>::is_empty")]
        steps: &'of [String],
        /// What is then true.
        shall: &'of str,
        /// The values it tries of a field with a bound.
        #[serde(skip_serializing_if = "<[Case]>::is_empty")]
        cases: &'of [Case],
        /// What proves it: a scenario or a check.
        held_by: String,
    },
}

/// What `make:spec` was given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The spec's name.
    pub(crate) name: &'given str,
    /// `--intent`.
    pub(crate) intent: &'given str,
    /// Each `--capability`.
    pub(crate) capabilities: Vec<String>,
    /// Each `--recipe`.
    pub(crate) recipes: Vec<String>,
    /// Each `--out`.
    pub(crate) out: Vec<String>,
    /// Each `--ruler`.
    pub(crate) rulers: Vec<String>,
    /// `--review`.
    pub(crate) review: bool,
    /// Each `--answer`, which whoever asked for the change gave.
    pub(crate) answers: Vec<String>,
    /// Each `--assume`, which nobody gave.
    pub(crate) assumed: Vec<String>,
}

impl Record for Spec {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !product::is_kebab(&self.name, 1) {
            out.push(format!(
                "`{}` is not a spec's name: lower-case words joined by `-`",
                self.name
            ));
        }
        if !product::says(&self.intent) {
            out.push("a spec needs `intent`, one line saying what it ships".to_owned());
        }
        if !self.out.iter().all(|line| product::says(line)) {
            out.push("each `out` is one line saying what the spec leaves out".to_owned());
        }
        out.extend(
            self.rulers
                .iter()
                .filter(|path| Area::of(path) != Area::Ruler)
                .map(|path| {
                    format!("`{path}` measures nothing, so a run may change it at `code` as it is")
                }),
        );
        if self.capabilities.is_empty() && self.requirements.is_empty() {
            out.push(
                "a spec names the `capabilities` it is for, or has a `[[requirement]]`".to_owned(),
            );
        }
        out.extend(self.answers.problems());
        out.extend(knowledge::problems(&self.decisions));
        for (nth, one) in self.capabilities.iter().enumerate() {
            if self.capabilities.iter().take(nth).any(|other| other == one) {
                out.push(format!("the capability `{one}` is given twice"));
            }
        }
        for (nth, one) in self.requirements.iter().enumerate() {
            let mut earlier = self.requirements.iter().take(nth);
            if !product::is_kebab(&one.id, 1) || earlier.any(|other| other.id == one.id) {
                out.push(format!(
                    "`{}` is not a requirement's `id`: lower-case words joined by `-`, which no \
                     other has",
                    one.id
                ));
            }
            if !product::says(&one.when) || !product::says(&one.shall) {
                out.push(format!(
                    "the requirement `{}` needs `when` and `shall`, one line each",
                    one.id
                ));
            }
            let held = one.held_by.strip_prefix(CHECK);
            if !held.is_some_and(|name| check::names().any(|check| check == name)) {
                out.push(format!(
                    "the requirement `{}` is held by `{}`, which is no check of `ignibyte \
                     check`: {}; what a page does is a scenario of a capability",
                    one.id,
                    one.held_by,
                    check::names()
                        .map(|name| format!("`{CHECK}{name}`"))
                        .collect::<Vec<String>>()
                        .join(", ")
                ));
            }
        }
        out
    }
}

impl Spec {
    /// Each of the spec's `recipes` that is no command that makes a part,
    /// one line each. A done spec is not judged: it tells what was built with
    /// the recipes of its day.
    ///
    /// # Errors
    ///
    /// [`Error::Recipe`] when the catalog does not parse.
    fn unmade(&self) -> Result<Vec<String>, Error> {
        if self.state == State::Done {
            return Ok(Vec::new());
        }
        let makers = catalog::makers()?;
        Ok(self
            .recipes
            .iter()
            .filter(|given| {
                let command = given.split(' ').next().unwrap_or_default();
                !makers
                    .iter()
                    .any(|maker| maker.command == format!("ignibyte {command}"))
            })
            .map(|given| {
                format!(
                    "`{given}` is not a recipe's command, as `make:entity Note` is; `ignibyte find \
                     <text> --kind recipe` says which there are"
                )
            })
            .collect())
    }

    /// The file's text.
    fn text(&self, has_rows: bool) -> String {
        let mut out = format!(
            "name = {}\nstate = \"open\"\nintent = {}\n{}{}{}",
            entity::quote(&self.name),
            entity::quote(&self.intent),
            entity::array("capabilities", &self.capabilities),
            entity::array("recipes", &self.recipes),
            entity::array("out", &self.out)
        );
        // Written when empty too: a key put after the tables below is one of theirs.
        out.push_str(&entity::array("rulers", &self.rulers));
        if self.review {
            out.push_str("review = true\n");
        }
        if self.is_asked() {
            out.push_str(&self.answers.text(has_rows));
        }
        for one in &self.requirements {
            out.push_str(&format!(
                "\n[[requirement]]\nid = {}\nwhen = {}\nshall = {}\nheld_by = {}\n",
                entity::quote(&one.id),
                entity::quote(&one.when),
                entity::quote(&one.shall),
                entity::quote(&one.held_by)
            ));
        }
        for one in &self.decisions {
            out.push_str(&one.text());
        }
        out
    }

    /// The record's lines that are the spec's own: its fields, and each decision.
    fn own(&self) -> Vec<Line<'_>> {
        let mut out = vec![self.first()];
        out.extend(self.decisions.iter().map(|one| Line::Decision {
            id: &one.id,
            revision: one.revision,
            says: &one.says,
            because: one.because,
            from: &one.from,
            states: &one.states,
            holds: &one.holds,
        }));
        out
    }

    /// The record's first line, without its hash.
    fn first(&self) -> Line<'_> {
        Line::Spec {
            schema: SCHEMA,
            name: &self.name,
            intent: &self.intent,
            capabilities: &self.capabilities,
            recipes: &self.recipes,
            out: &self.out,
            rulers: &self.rulers,
            review: self.review.then_some(true),
            answers: self.answers.told(),
        }
    }

    /// Whether the questions are put to it: a change for no capability shows
    /// nobody anything.
    const fn is_asked(&self) -> bool {
        !self.capabilities.is_empty()
    }

    /// Whether the change is of rows: a capability it is for uses an entity, or a
    /// page of an entity's table.
    fn has_rows(&self, model: &Model) -> bool {
        model
            .capabilities
            .iter()
            .filter(|(_, one)| self.capabilities.contains(&one.name))
            .flat_map(|(_, one)| &one.uses)
            .any(|thing| {
                let is_page = thing.starts_with("page:") && thing.contains('/');
                thing.starts_with("entity:") || thing.starts_with("action:") || is_page
            })
    }

    /// Each question put to it that has no answer, a line each.
    fn unanswered(&self, model: &Model) -> Vec<String> {
        if !self.is_asked() {
            return Vec::new();
        }
        self.answers
            .missing(self.has_rows(model))
            .into_iter()
            .map(|(name, question)| format!("`[answers.{name}]`: {question}"))
            .collect()
    }

    /// The record: the spec with what `model` says of its capabilities.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`], from `path`, when the model lacks a capability, or a rule one
    /// of them keeps.
    fn record(&self, path: &str, model: &Model) -> Result<String, Error> {
        let mut lines = self.own();
        let mut missing = Vec::new();
        let mut rules: Vec<&str> = Vec::new();
        for name in &self.capabilities {
            let found = model.capabilities.iter().find(|(_, one)| one.name == *name);
            let Some((_, capability)) = found else {
                missing.push(format!(
                    "{path}: the product model has no capability `{name}`; `ignibyte \
                     make:capability {name}` writes it"
                ));
                continue;
            };
            lines.push(Line::Capability {
                name: &capability.name,
                uses: &capability.uses,
            });
            for rule in &capability.rules {
                if !model.rules.iter().any(|(_, one)| one.name == *rule) {
                    missing.push(format!(
                        "{path}: the capability `{name}` keeps the rule `{rule}`, which the \
                         product model does not have; `ignibyte make:rule {rule}` writes it"
                    ));
                }
                if !rules.contains(&rule.as_str()) {
                    rules.push(rule);
                }
            }
            lines.extend(capability.scenarios.iter().map(|one| {
                let id = format!("{}/{}", capability.name, one.id);
                Line::Requirement {
                    held_by: format!("{}{id}", product::SCENARIO),
                    id,
                    when: &one.starts,
                    steps: &one.steps,
                    shall: &one.outcome,
                    cases: &one.cases,
                }
            }));
        }
        if !missing.is_empty() {
            return Err(Error::Specs(missing));
        }
        lines.extend(self.requirements.iter().map(|one| Line::Requirement {
            id: one.id.clone(),
            when: &one.when,
            steps: &[],
            shall: &one.shall,
            cases: &[],
            held_by: one.held_by.clone(),
        }));
        lines.extend(
            model
                .rules
                .iter()
                .filter(|(_, rule)| rules.contains(&rule.name.as_str()))
                .map(|(_, rule)| Line::Rule {
                    name: &rule.name,
                    says: &rule.says,
                    held_by: &rule.held_by,
                }),
        );
        let mut text = String::new();
        for line in &lines {
            text.push_str(&json(line)?);
            text.push('\n');
        }
        Ok(sealed(&text))
    }

    /// What is wrong with the record `held` of this spec, which is done:
    /// none when it is as it was written, and the spec's own.
    fn broken(&self, held: Option<&str>) -> Result<Option<&'static str>, Error> {
        let Some(held) = held else {
            return Ok(Some(
                "it is done, and its record is missing; take the record from the history",
            ));
        };
        let Some(open) = opened(held) else {
            return Ok(Some("its record has no hash in its first line"));
        };
        if sealed(&open) != held {
            return Ok(Some(
                "its record is not what its hash was taken of; take the record from the history",
            ));
        }
        let own: Vec<String> = self.own().iter().map(json).collect::<Result<_, Error>>()?;
        let mut held = open.lines();
        let is_own = own.iter().all(|line| held.next() == Some(line.as_str()));
        if !is_own || held.any(|line| line.starts_with(DECIDED)) {
            return Ok(Some(
                "it is done, and it no longer says what its record does; open a new spec for a \
                 new change",
            ));
        }
        Ok(None)
    }
}

/// What a spec's record promises.
#[derive(Debug)]
pub(crate) struct Promise {
    /// The record's hash.
    pub(crate) hash: String,
    /// What proves each requirement: `scenario:…` or `check:…`, each once,
    /// in the record's order.
    pub(crate) proofs: Vec<String>,
}

/// The spec `name` of the app at `root`; none when it has none.
fn named(root: &Path, name: &str) -> Result<Option<Spec>, Error> {
    let specs: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(specs
        .into_iter()
        .map(|(_, spec)| spec)
        .find(|spec| spec.name == name))
}

/// The path, in the app, of the spec `name`.
pub(crate) fn path(name: &str) -> String {
    format!("{SPECS}/{name}{SUFFIX}")
}

/// What the spec `name` says, as far as what it rests on is judged by it; none when
/// the app has no such spec.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn plan(root: &Path, name: &str) -> Result<Option<Plan>, Error> {
    Ok(named(root, name)?.map(|spec| Plan {
        says_who: spec.answers.says_who(),
        capabilities: spec.capabilities,
        recipes: spec.recipes,
        checks: spec
            .requirements
            .into_iter()
            .map(|one| one.held_by)
            .collect(),
        decisions: spec.decisions,
    }))
}

/// The state of the spec `name`; none when the app has no such spec.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn state(root: &Path, name: &str) -> Result<Option<State>, Error> {
    Ok(named(root, name)?.map(|spec| spec.state))
}

/// Whether the spec `name` names `path`, a file that measures the app, as one
/// it changes.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn measures(root: &Path, name: &str, path: &str) -> Result<bool, Error> {
    Ok(named(root, name)?.is_some_and(|spec| spec.rulers.iter().any(|one| one == path)))
}

/// Whether the spec `name` asks that somebody looks at the change before it completes.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn is_reviewed(root: &Path, name: &str) -> Result<bool, Error> {
    Ok(named(root, name)?.is_some_and(|spec| spec.review))
}

/// The questions the spec `name` leaves open, a line each.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn unanswered(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    let Some(spec) = named(root, name)? else {
        return Ok(Vec::new());
    };
    Ok(spec.unanswered(&product::model(root)?))
}

/// What the spec `name` assumes and nobody said, a line each.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn assumed(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    Ok(named(root, name)?.map_or_else(Vec::new, |spec| spec.answers.assumed()))
}

/// What everyone who reads a row of an entity the spec `name` is for sees of
/// it, a line for each entity: nothing but the plan says whether that is
/// meant.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn shown(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    let Some(spec) = named(root, name)? else {
        return Ok(Vec::new());
    };
    let model = product::model(root)?;
    let uses: Vec<&str> = model
        .capabilities
        .iter()
        .filter(|(_, one)| spec.capabilities.contains(&one.name))
        .flat_map(|(_, one)| one.uses.iter().map(String::as_str))
        .collect();
    let entities = entity::specs(root)?;
    let touched = entities.iter().filter(|(_, one)| {
        let table = format!("page:{}/", one.table);
        uses.iter()
            .any(|thing| *thing == format!("entity:{}", one.name) || thing.starts_with(&table))
    });
    Ok(touched
        .filter(|(_, one)| one.access.is_some())
        .map(|(_, one)| {
            let open = one.fields.iter().filter(|(_, field)| field.read.is_none());
            let names: Vec<&str> = open.map(|(name, _)| name.as_str()).collect();
            format!("{}, for {}: {}", one.name, one.readers(), names.join(", "))
        })
        .collect())
}

/// Puts the spec `name` in `state`; it is left alone when it is in it, and
/// when there is none.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused, and [`Error::Io`] when the file
/// cannot be written.
pub(crate) fn set(root: &Path, name: &str, state: State) -> Result<(), Error> {
    let Some(spec) = named(root, name)?.filter(|spec| spec.state != state) else {
        return Ok(());
    };
    let path = root.join(places(&spec)?.0.path);
    let text = engine::read(&path)?.unwrap_or_default();
    let lines: Vec<String> = text
        .lines()
        .map(|line| match line.split_once('=') {
            Some((key, _)) if key.trim() == "state" => format!("state = \"{}\"", state.name()),
            _ => line.to_owned(),
        })
        .collect();
    fs::write(&path, lines.join("\n") + "\n")
        .map_err(Error::io(format!("write {}", path.display())))
}

/// What the record of the spec `name` promises.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no such spec or record, or the record
/// is not what its hash was taken of.
pub(crate) fn promise(root: &Path, name: &str) -> Result<Promise, Error> {
    let refused = |reason: &str| Error::Refused(format!("the spec `{name}`: {reason}"));
    let spec = named(root, name)?
        .ok_or_else(|| refused("there is none; `ignibyte make:spec` writes it"))?;
    let path = places(&spec)?.1.path;
    let held = engine::read(&root.join(&path))?
        .ok_or_else(|| refused("its record is missing; `ignibyte regenerate` writes it"))?;
    let whole = opened(&held).is_some_and(|open| sealed(&open) == held);
    let lines: Vec<Value> = held
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let hash = lines.first().and_then(|line| line.get("hash")?.as_str());
    let Some(hash) = hash.filter(|_| whole) else {
        return Err(refused("its record is not what its hash was taken of"));
    };
    let mut proofs: Vec<String> = Vec::new();
    let held = lines
        .iter()
        .filter_map(|line| line.get("held_by")?.as_str());
    for proof in held {
        if !proofs.iter().any(|one| one == proof) {
            proofs.push(proof.to_owned());
        }
    }
    Ok(Promise {
        hash: hash.to_owned(),
        proofs,
    })
}

/// `line` as the record's JSON.
fn json(line: &Line<'_>) -> Result<String, Error> {
    serde_json::to_string(line)
        .map_err(|error| Error::Recipe(format!("a spec's record is not written as JSON: {error}")))
}

/// `text`, a record with no hash, with the hash of it at the end of its
/// first line.
fn sealed(text: &str) -> String {
    let hash = rustal_wf::digest(text);
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let first = first.strip_suffix('}').unwrap_or(first);
    format!("{first},{HASHED}{hash}\"}}\n{rest}")
}

/// The record `text` without its hash; none when it has none.
fn opened(text: &str) -> Option<String> {
    let (first, rest) = text.split_once('\n')?;
    let (first, _) = first.rsplit_once(&format!(",{HASHED}"))?;
    Some(format!("{first}}}\n{rest}"))
}

/// `ignibyte make:spec`.
///
/// # Errors
///
/// [`Error::Specs`] when the spec is refused or names what the
/// model lacks, [`Error::Refused`] when the app has the spec or has no
/// product model, and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let answers = Answers::parse(&given.answers, &given.assumed).map_err(Error::Specs)?;
    let spec = Spec {
        name: given.name.to_owned(),
        state: State::Open,
        intent: given.intent.to_owned(),
        capabilities: given.capabilities,
        recipes: given.recipes,
        out: given.out,
        rulers: given.rulers,
        review: given.review,
        answers,
        requirements: Vec::new(),
        decisions: Vec::new(),
    };
    let mut problems = spec.problems();
    problems.extend(spec.unmade()?);
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let model = product::model(root)?;
    let plan = planned(&spec, &model)?;
    record::absent(root, &format!("make:spec {}", spec.name), &plan)?;
    if mode == Mode::Write
        && let Some(reason) = knowledge::waits(root, Some(&spec.recipes))?
    {
        return Err(Error::Refused(reason));
    }
    let mut lines = engine::apply(root, &plan, mode)?;
    let open = spec.unanswered(&model);
    if mode == Mode::Write && !open.is_empty() {
        lines.push(format!(
            "the plan waits for an answer to each of these; {ANSWERING}:"
        ));
        lines.extend(open.into_iter().map(|line| format!("  {line}")));
    }
    Ok(lines)
}

/// What `regenerate` writes for the app's specs: each open one's record.
/// A done one's record is only held to its hash and to its spec.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused, and each done one
/// whose record is not as it was.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let specs: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let model = product::model(root)?;
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for (path, spec) in &specs {
        problems.extend(
            spec.unmade()?
                .into_iter()
                .map(|line| format!("{path}: {line}")),
        );
        if spec.state == State::Open {
            match planned(spec, &model) {
                Ok(plan) => out.extend(plan),
                Err(Error::Specs(lines)) => problems.extend(lines),
                Err(error) => return Err(error),
            }
            continue;
        }
        let (seam, at) = places(spec)?;
        let held = engine::read(&root.join(&at.path))?;
        if let Some(reason) = spec.broken(held.as_deref())? {
            problems.push(format!("{path}: {reason}"));
        }
        // Both are the recipe's files, and neither is rewritten.
        out.push(seam);
        out.push(Planned {
            text: held.unwrap_or_default(),
            ..at
        });
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

/// The two files of `spec`, itself and its record, without their texts.
fn places(spec: &Spec) -> Result<(Planned, Planned), Error> {
    let recipe = catalog::recipe("spec")?;
    let file = |id: &str, text: String| {
        let output = recipe.output(id)?;
        Ok(Planned {
            path: render::path(&recipe, &output.path, &[("file", &spec.name)])?,
            kind: output.kind,
            recipe: recipe.id.clone(),
            text,
            region: None,
            anchor: None,
        })
    };
    Ok((file("spec", String::new())?, file("record", String::new())?))
}

/// The files of `spec`, its record as `model` makes it.
fn planned(spec: &Spec, model: &Model) -> Result<Vec<Planned>, Error> {
    let (seam, record) = places(spec)?;
    let text = spec.record(&seam.path, model)?;
    let spec = spec.text(spec.has_rows(model));
    Ok(vec![
        Planned { text: spec, ..seam },
        Planned { text, ..record },
    ])
}
