//! Whether what a plan decided is what its sources say, and whether the scenarios
//! that hold a decision try it: each typed value against the parsed spec, and each
//! bound that is kept against the cases on either side of it.

use std::collections::BTreeSet;
use std::path::Path;

use rustal_wf::Phase;

use crate::engine;
use crate::entity;
use crate::entity::Field;
use crate::entity::Spec;
use crate::error::Error;
use crate::knowledge::address::Address;
use crate::knowledge::decision;
use crate::knowledge::decision::Because;
use crate::knowledge::decision::Decision;
use crate::knowledge::judge;
use crate::knowledge::number;
use crate::knowledge::number::Bound;
use crate::knowledge::number::Number;
use crate::knowledge::plan::Plan;
use crate::knowledge::scope;
use crate::knowledge::scope::Sources;
use crate::knowledge::source::Found;
use crate::knowledge::source::Tree;
use crate::product::Capability;
use crate::product::Case;
use crate::product::Scenario;
use crate::product::Then;
use crate::scenarios;

/// The folder of the actions' specs.
const ACTIONS: &str = "actions";

/// What the name of one ends in.
const ACTION: &str = ".action.toml";

/// The word that opens a line left to a reader.
const REVIEW: &str = "for review:";

/// How a plan's decisions are applied.
#[derive(Clone, Debug, Default)]
pub(crate) struct Applied {
    /// What does not agree.
    pub(crate) reasons: Vec<String>,
    /// Each decision and source whose bounds the cases try: `<id> <address>`.
    pub(crate) matched: BTreeSet<String>,
    /// What no machine can tell, a line each.
    pub(crate) review: Vec<String>,
}

/// A rule of a field, as another file than the entity's has it.
struct Told {
    /// Who has it: `make:action SetDeposit`.
    by: String,
    /// The entities it is on.
    entities: Vec<String>,
    /// The field's name.
    name: String,
    /// The field.
    field: Field,
}

/// Judges `plan` at `phase`.
///
/// # Errors
///
/// What the sources and the files return.
pub(super) fn agrees(
    root: &Path,
    phase: Phase,
    sources: &Sources,
    plan: &Plan,
) -> Result<Applied, Error> {
    let mut out = Applied::default();
    let capabilities = sources.now.capabilities()?;
    let drafted = scope::drafted(sources)?;
    let told = told(&sources.now, plan, phase)?;
    let base = sources.base.entities()?;
    for decision in &plan.decisions {
        let held = held(decision, &capabilities);
        unheld(decision, plan, &capabilities, &mut out);
        states(sources, decision, &mut out)?;
        for address in decision.sources() {
            let Address::Field(entity, name) = &address else {
                continue;
            };
            let Some(field) = field(&sources.now, entity, name)? else {
                continue;
            };
            let known = Known {
                plan,
                told: &told,
                held: &held,
                capabilities: &capabilities,
                drafted: &drafted,
                base: &base,
                phase,
            };
            known.field(decision, &address, (entity, name), &field, &mut out);
        }
        if phase > Phase::Plan {
            for (capability, scenario) in &held {
                out.reasons
                    .extend(unexercised(root, decision, capability, scenario)?);
            }
        }
        review(decision, &held, &mut out);
    }
    Ok(out)
}

/// What a decision on a field is held to.
struct Known<'plan> {
    /// The plan.
    plan: &'plan Plan,
    /// The rules other files have of fields.
    told: &'plan [Told],
    /// The scenarios that hold the decision.
    held: &'plan [(&'plan Capability, &'plan Scenario)],
    /// The app's capabilities.
    capabilities: &'plan [(String, Capability)],
    /// What the run drafted.
    drafted: &'plan [Address],
    /// The entities the run began from, each with its file.
    base: &'plan [(String, Spec)],
    /// The phase the run is at.
    phase: Phase,
}

impl Known<'_> {
    /// Holds `decision` to what the plan does with the field `(entity, name)` at
    /// `address`: one that is kept is tried at its bounds, and one that the plan writes,
    /// or tries, is not set aside.
    fn field(
        &self,
        decision: &Decision,
        address: &Address,
        (entity, name): (&String, &String),
        field: &Field,
        out: &mut Applied,
    ) {
        let is_aside = decision.because == Because::Aside;
        if decision.because == Because::Changes && self.is_as_it_was(entity, name, field) {
            out.review.push(format!(
                "{REVIEW} {} says that the plan changes {address}, which is as it was",
                decision.place()
            ));
        }
        if !is_aside && decision.because != Because::Keeps {
            return;
        }
        let place = decision.place();
        let of = format!("{entity}/{name}");
        let told = self.told.iter();
        let told: Vec<&Told> = told
            .filter(|one| one.name == *name && one.entities.contains(entity))
            .collect();
        let writer = told.first().map(|one| one.by.clone()).or_else(|| {
            let mut commands = judge::commands(self.plan).into_iter();
            let writes = commands.find(|command| {
                command.entities().contains(&entity.as_str())
                    && command.writes().contains(&name.as_str())
            });
            writes.map(|command| command.called())
        });
        let trying = self.trying(&of);
        if is_aside {
            let Some(by) = writer.clone().or_else(|| trying.first().cloned()) else {
                return;
            };
            out.reasons.push(format!(
                "contradicts {place}: it sets {address} aside, and `{by}` is of it; say with \
                 `because` whether the plan `keeps` or `changes` it"
            ));
        }
        for one in &told {
            out.reasons.extend(differs(&place, address, field, one));
        }
        let is_drafted = self.held.iter().any(|(capability, scenario)| {
            let at = Address::Scenario(capability.name.clone(), scenario.id.clone());
            self.drafted.contains(&at)
        });
        let bounds = number::bounds(field);
        if bounds.is_empty() || !(writer.is_some() || is_drafted || is_aside) {
            return;
        }
        let cases: Vec<&Case> = self
            .held
            .iter()
            .flat_map(|(_, scenario)| &scenario.cases)
            .filter(|case| case.field == of)
            .collect();
        let faults = tried(&place, address, &bounds, &cases);
        if faults.is_empty() {
            out.matched.insert(format!("{} {address}", decision.id));
        }
        out.reasons.extend(faults);
    }

    /// Whether the field `name` of `entity`, which is `field` now, is as the run began from
    /// it, though the code is there.
    fn is_as_it_was(&self, entity: &str, name: &str, field: &Field) -> bool {
        let was = self
            .base
            .iter()
            .find(|(_, one)| one.name == entity)
            .and_then(|(_, one)| one.field(name));
        self.phase > Phase::Plan && was == Some(field)
    }

    /// The scenarios the run drafted whose cases try the field `of`.
    fn trying(&self, of: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (_, capability) in self.capabilities {
            for scenario in &capability.scenarios {
                let at = Address::Scenario(capability.name.clone(), scenario.id.clone());
                if self.drafted.contains(&at) && scenario.cases.iter().any(|case| case.field == of)
                {
                    out.push(at.to_string());
                }
            }
        }
        out
    }
}

/// The scenarios that hold `decision`, each with its capability.
fn held<'model>(
    decision: &Decision,
    capabilities: &'model [(String, Capability)],
) -> Vec<(&'model Capability, &'model Scenario)> {
    let mut out = Vec::new();
    for (name, id) in decision.scenarios() {
        for (_, capability) in capabilities {
            if capability.name == name {
                let mut scenarios = capability.scenarios.iter();
                out.extend(
                    scenarios
                        .find(|one| one.id == id)
                        .map(|scenario| (capability, scenario)),
                );
            }
        }
    }
    out
}

/// Holds `decision` to being shown by something there is, when it says what the app
/// does.
fn unheld(
    decision: &Decision,
    plan: &Plan,
    capabilities: &[(String, Capability)],
    out: &mut Applied,
) {
    let place = decision.place();
    let shows = matches!(decision.because, Because::Keeps | Because::Changes);
    if decision.holds.is_empty() && shows {
        out.reasons.push(format!(
            "unheld {place}: `holds` names the scenario that shows it"
        ));
    }
    for (name, id) in decision.scenarios() {
        let is_there = capabilities.iter().any(|(_, one)| {
            one.name == name && one.scenarios.iter().any(|scenario| scenario.id == id)
        });
        if !is_there {
            out.reasons.push(format!(
                "unheld {place}: the model has no scenario `{name}/{id}`"
            ));
        }
    }
    for held in &decision.holds {
        if held.starts_with("check:") && !plan.checks.contains(held) {
            out.reasons.push(format!(
                "unheld {place}: no `[[requirement]]` of the spec is held by `{held}`"
            ));
        }
    }
}

/// The field `name` of `entity` in `tree`; none when there is none.
fn field(tree: &Tree, entity: &str, name: &str) -> Result<Option<Field>, Error> {
    let entities = tree.entities()?;
    let found = entities.iter().find(|(_, one)| one.name == entity);
    Ok(found.and_then(|(_, one)| one.field(name)).cloned())
}

/// Holds what `decision` states to what its sources say, key by key.
fn states(sources: &Sources, decision: &Decision, out: &mut Applied) -> Result<(), Error> {
    let place = decision.place();
    let tree = match decision.because {
        Because::Changes | Because::Absent => &sources.base,
        _ => &sources.now,
    };
    let mut typed: Vec<(Address, toml::Table)> = Vec::new();
    for address in decision.sources() {
        let Found::Here(passage) = tree.find(&address)? else {
            continue;
        };
        if let Some(table) = table(&address, &passage.text) {
            typed.push((address, table));
        }
    }
    for (key, stated) in &decision.states {
        let had = typed.iter();
        let had: Vec<(&Address, &toml::Value)> = had
            .filter_map(|(address, table)| Some((address, table.get(key)?)))
            .collect();
        let Some((_, first)) = had.first() else {
            let names: Vec<String> = typed.iter().map(|(one, _)| one.to_string()).collect();
            out.reasons.push(format!(
                "contradicts {place}: {} has no `{key}`",
                if names.is_empty() {
                    "what it rests on".to_owned()
                } else {
                    names.join(", ")
                }
            ));
            continue;
        };
        // One value is stated of them all, so each must have it.
        let end = if had.iter().all(|(_, value)| is_same(value, first)) {
            ""
        } else {
            "; its sources do not agree, so each takes a decision of its own"
        };
        for (address, value) in &had {
            if !is_same(value, stated) {
                out.reasons.push(format!(
                    "contradicts {place}: {address} has {key} = {}, and the decision states \
                     {key} = {}{end}",
                    plain(value),
                    plain(stated)
                ));
            }
        }
    }
    if decision.because != Because::Keeps {
        return Ok(());
    }
    for address in decision.sources() {
        let Address::Field(entity, name) = &address else {
            continue;
        };
        let Some(field) = field(tree, entity, name)? else {
            continue;
        };
        for bound in number::bounds(&field) {
            if !decision.states.contains_key(bound.key) {
                out.reasons.push(format!(
                    "contradicts {place}: {address} has {} = {}, and the decision keeps it and \
                     states none",
                    bound.key, bound.text
                ));
            }
        }
        let moves = [("min", &field.min), ("max", &field.max)].into_iter();
        let limits = moves.filter_map(|(key, limit)| Some((key, limit.as_ref()?)));
        for (key, limit) in limits {
            let text = number::typed(limit);
            if Number::read(&text).is_none() {
                out.review.push(format!(
                    "{REVIEW} {place}: {address} has {key} = {text}, which moves with the year"
                ));
            }
        }
    }
    Ok(())
}

/// What the passage `text` at `address` says by key; none for one of words.
fn table(address: &Address, text: &str) -> Option<toml::Table> {
    let whole: toml::Table = toml::from_str(text).ok()?;
    match address {
        Address::Field(_, name) => {
            // Its line stands under `[fields]`, or in a table of its own.
            let own = whole
                .get("fields")
                .and_then(toml::Value::as_table)
                .unwrap_or(&whole);
            own.get(name)?.as_table().cloned()
        }
        Address::Guard(..) => whole.get("guard")?.as_array()?.first()?.as_table().cloned(),
        Address::Entity(_) => {
            let mut out = whole;
            for key in ["access", "public"] {
                if let Some(toml::Value::Table(inner)) = out.remove(key) {
                    out.extend(inner);
                }
            }
            Some(out)
        }
        Address::Thing(..) => Some(whole),
        _ => None,
    }
}

/// `value` as it is typed, without its quotes.
fn plain(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        other => decision::written(other),
    }
}

/// Whether two values are one, a number however it is written.
fn is_same(one: &toml::Value, other: &toml::Value) -> bool {
    let (one, other) = (plain(one), plain(other));
    match (Number::read(&one), Number::read(&other)) {
        (Some(one), Some(other)) => one.is(other),
        _ => one == other,
    }
}

/// The fields the recipes of `plan` give in their own words, and once there is code
/// the ones its actions' specs have.
fn told(tree: &Tree, plan: &Plan, phase: Phase) -> Result<Vec<Told>, Error> {
    let mut out = Vec::new();
    for command in judge::commands(plan) {
        let lines: Vec<String> = command
            .given(&["field"])
            .into_iter()
            .map(str::to_owned)
            .collect();
        let entities: Vec<String> = command.entities().into_iter().map(str::to_owned).collect();
        let (fields, _) = entity::field_lines(&lines);
        for (name, field) in fields {
            out.push(Told {
                by: command.called(),
                entities: entities.clone(),
                name,
                field,
            });
        }
    }
    if phase == Phase::Plan {
        return Ok(out);
    }
    let paths = engine::within(&tree.folder().join(ACTIONS))?;
    for path in paths {
        if !path.ends_with(ACTION) {
            continue;
        }
        let path = format!("{ACTIONS}/{path}");
        let Ok(spec) = toml::from_str::<toml::Table>(&tree.text(&path)?) else {
            continue;
        };
        let mut entities: Vec<String> = Vec::new();
        entities.extend(
            spec.get("on")
                .and_then(toml::Value::as_str)
                .map(str::to_owned),
        );
        let writes = spec.get("writes").and_then(toml::Value::as_array);
        let writes = writes.map(Vec::as_slice).unwrap_or_default().iter();
        entities.extend(writes.filter_map(toml::Value::as_str).map(str::to_owned));
        let fields = spec.get("fields").and_then(toml::Value::as_table);
        let fields = fields.into_iter().flatten();
        for (name, value) in fields {
            if let Ok(field) = value.clone().try_into::<Field>() {
                out.push(Told {
                    by: path.clone(),
                    entities: entities.clone(),
                    name: name.clone(),
                    field,
                });
            }
        }
    }
    Ok(out)
}

/// Where `told` has another bound than `field`, which the decision `place` keeps.
fn differs(place: &str, address: &Address, field: &Field, told: &Told) -> Vec<String> {
    let ends = [
        ("min", &field.min, &told.field.min),
        ("max", &field.max, &told.field.max),
    ];
    let mut out = Vec::new();
    for (key, own, other) in ends {
        let own = own.as_ref().map(number::typed);
        let other = other.as_ref().map(number::typed);
        let is_one = match (&own, &other) {
            (Some(own), Some(other)) => is_same(
                &toml::Value::from(own.as_str()),
                &toml::Value::from(other.as_str()),
            ),
            (None, None) => true,
            _ => false,
        };
        if !is_one {
            let say = |limit: Option<String>| {
                limit.map_or_else(|| format!("no `{key}`"), |limit| format!("{key} = {limit}"))
            };
            out.push(format!(
                "contradicts {place}: {address} has {}, and `{}` gives `{}` {}",
                say(own),
                told.by,
                told.name,
                say(other)
            ));
        }
    }
    out
}

/// What `cases` leave untried, or try wrongly, of `bounds`.
fn tried(place: &str, address: &Address, bounds: &[Bound], cases: &[&Case]) -> Vec<String> {
    let mut out = Vec::new();
    for case in cases {
        let value = Number::read(&case.value);
        let holds: Option<Vec<bool>> =
            value.and_then(|value| bounds.iter().map(|bound| bound.holds(value)).collect());
        let is_right = holds.map(|all| all.into_iter().all(|holds| holds));
        if is_right != Some(case.then == Then::Accepted) {
            let edges: Vec<String> = bounds
                .iter()
                .map(|bound| {
                    format!(
                        "{} = {}, so {} is accepted and {} refused",
                        bound.key, bound.text, bound.text, bound.past
                    )
                })
                .collect();
            out.push(format!(
                "misapplied {place} {address}: a case says {} is {}, and the source has {}",
                case.value,
                case.then.name(),
                edges.join("; ")
            ));
        }
    }
    for bound in bounds {
        let has = |value: &str, then: Then| {
            let wanted = Number::read(value);
            cases.iter().any(|case| {
                let tried = Number::read(&case.value);
                case.then == then
                    && matches!((tried, wanted), (Some(one), Some(other)) if one.is(other))
            })
        };
        let missing: Vec<String> = [
            (bound.text.as_str(), Then::Accepted),
            (bound.past.as_str(), Then::Refused),
        ]
        .into_iter()
        .filter(|(value, then)| !has(value, *then))
        .map(|(value, then)| format!("{value} {}", then.name()))
        .collect();
        if missing.is_empty() {
            continue;
        }
        // A case that is there and stands elsewhere is one tried at a wrong value.
        let is_elsewhere = missing.len() == 1
            && cases.iter().any(|case| {
                let value = Number::read(&case.value);
                let wanted = [&bound.text, &bound.past].map(|text| Number::read(text));
                value.is_some_and(|value| wanted.into_iter().flatten().all(|edge| !edge.is(value)))
            });
        let fault = if is_elsewhere {
            "misapplied"
        } else {
            "unapplied"
        };
        out.push(format!(
            "{fault} {place} {address}: it has {} = {}, and no case of a scenario in `holds` \
             tries {}",
            bound.key,
            bound.text,
            missing.join(", nor ")
        ));
    }
    out
}

/// `text`, the spec of `scenario`, less the words it has from the model: they say what a
/// step is called, and do nothing.
fn beside_its_words(text: String, scenario: &Scenario) -> String {
    let words = [&scenario.starts, &scenario.outcome].into_iter();
    words.chain(&scenario.steps).fold(text, |text, words| {
        let single = format!("'{}'", words.replace('\\', "\\\\").replace('\'', "\\'"));
        let double = format!("{words:?}");
        let written = if text.contains(&single) {
            single
        } else {
            double
        };
        text.replacen(&written, "", 1)
    })
}

/// Whether `text`, the code of a spec, has `value`: a number by what it is, whole, so that
/// 125.49 is no 25.49, and anything else as it is written.
fn has(text: &str, value: &str) -> bool {
    let Some(wanted) = Number::read(value) else {
        return text.contains(value);
    };
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '_')))
        .filter_map(|word| Number::read(word.trim_end_matches('.')))
        .any(|number| number.is(wanted))
}

/// The cases of `scenario` whose value `text`, its spec, never has but in the words of its
/// steps.
pub(crate) fn idle(text: String, scenario: &Scenario) -> Vec<&Case> {
    let text = beside_its_words(text, scenario);
    let cases = scenario.cases.iter();
    cases.filter(|case| !has(&text, &case.value)).collect()
}

/// A line for each of the [`idle`] cases of `scenario`, which `decision` rests on.
fn unexercised(
    root: &Path,
    decision: &Decision,
    capability: &Capability,
    scenario: &Scenario,
) -> Result<Vec<String>, Error> {
    if scenario.cases.is_empty() {
        return Ok(Vec::new());
    }
    let path = scenarios::path(&capability.name, &scenario.id);
    let text = engine::read(&root.join(&path))?.unwrap_or_default();
    Ok(idle(text, scenario)
        .into_iter()
        .map(|case| {
            format!(
                "unexercised {} capability:{}/{}: no step of {path} has {}, which its cases say \
                 is {}",
                decision.place(),
                capability.name,
                scenario.id,
                case.value,
                case.then.name()
            )
        })
        .collect())
}

/// Says what of `decision` a reader alone can tell.
fn review(decision: &Decision, held: &[(&Capability, &Scenario)], out: &mut Applied) {
    let place = decision.place();
    match decision.because {
        Because::Aside => out.review.push(format!(
            "{REVIEW} {place} sets {} aside: {}",
            decision.from.join(", "),
            decision.says
        )),
        Because::Asked | Because::Assumed => out.review.push(format!(
            "{REVIEW} {place} is {} and rests on nothing of the app: {}",
            decision.because.name(),
            decision.says
        )),
        Because::Keeps | Because::Changes => {
            for (capability, scenario) in held {
                out.review.push(format!(
                    "{REVIEW} {place}: that the words of capability:{}/{} say what the decision and \
                     its cases do",
                    capability.name, scenario.id
                ));
            }
        }
        Because::Absent => {}
    }
}
