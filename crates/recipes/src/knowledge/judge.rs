//! Whether a plan rests on what the app says: that each source the change touches came
//! back before it was decided on, and that what was decided agrees with it.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

use rustal_wf::Area;
use rustal_wf::Event;
use rustal_wf::Instant;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standpoint;

use crate::error::Error;
use crate::knowledge::address::Address;
use crate::knowledge::applied;
use crate::knowledge::command_line::Command;
use crate::knowledge::decision::Because;
use crate::knowledge::decision::Decision;
use crate::knowledge::drafts;
use crate::knowledge::hear;
use crate::knowledge::open;
use crate::knowledge::open::Open;
use crate::knowledge::plan;
use crate::knowledge::plan::Plan;
use crate::knowledge::scope;
use crate::knowledge::scope::Gatherer;
use crate::knowledge::scope::Need;
use crate::knowledge::scope::Scope;
use crate::knowledge::scope::Sources;
use crate::knowledge::source::Found;
use crate::specs;
use crate::workflow::git;
use crate::workflow::replay;

/// The proof of a plan whose sources were judged.
pub(crate) const PROOF: &str = "check:sources";

/// What opens the proof of one source a decision rests on.
pub(crate) const SOURCE: &str = "source:";

/// The proof of a plan that asked for none, being a regeneration alone.
const ALONE: &str = "sources:none, a regeneration alone";

/// How the sources of a run stand.
#[derive(Clone, Debug, Default)]
pub(crate) struct Verdict {
    /// Why its phase is held.
    pub(crate) reasons: Vec<String>,
    /// What the pass keeps.
    pub(crate) proofs: Vec<String>,
    /// What is said of a pass: what each decision rests on, and what is left to a
    /// reader.
    pub(crate) says: Vec<String>,
}

/// What a run's record tells of its drafts and its sources, in order.
pub(crate) fn instants(events: &[(String, Event)]) -> Vec<Instant<&str>> {
    let mut told: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, event) in events {
        if let Event::Returned { reading, .. } = event {
            let count = told.entry(reading).or_default();
            *count = count.saturating_add(1);
        }
    }
    let mut pieces: BTreeMap<(&str, &str, &str, usize), BTreeSet<usize>> = BTreeMap::new();
    let mut out = Vec::new();
    for (_, event) in events {
        match event {
            Event::Decided { sitting, drafts } => {
                out.extend(drafts.iter().map(|draft| Instant::Appeared {
                    sitting: sitting.as_deref(),
                    draft: draft.name.as_str(),
                    form: draft.form.as_str(),
                }));
            }
            // One that is told of twice was named twice, and is void.
            Event::Returned {
                reading,
                sitting,
                passages,
                ..
            } if told.get(reading.as_str()) == Some(&1) => {
                for one in passages {
                    let is_whole = one.piece.as_ref().is_none_or(|piece| {
                        let key = (
                            sitting.as_str(),
                            one.address.as_str(),
                            one.hash.as_str(),
                            piece.of,
                        );
                        let had = pieces.entry(key).or_default();
                        had.insert(piece.nth) && had.len() == piece.of
                    });
                    if is_whole {
                        out.push(Instant::Returned {
                            sitting: sitting.as_str(),
                            passage: one.address.as_str(),
                            version: one.hash.as_str(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether `address` came back in one of `versions`, to anyone.
fn came(instants: &[Instant<&str>], address: &str, versions: &[String]) -> bool {
    instants.iter().any(|one| match one {
        Instant::Returned {
            passage, version, ..
        } => *passage == address && versions.iter().any(|own| own == version),
        Instant::Appeared { .. } => false,
    })
}

/// Whether `address` was asked for and printed in one of `versions`.
fn printed(events: &[(String, Event)], address: &str, versions: &[String]) -> bool {
    events.iter().any(|(_, event)| match event {
        Event::Read { passages, .. } => passages
            .iter()
            .any(|one| one.address == address && versions.contains(&one.hash)),
        _ => false,
    })
}

/// The command that reads `addresses`.
fn reading(addresses: &[&Address]) -> String {
    let words: Vec<String> = addresses.iter().map(|one| one.word()).collect();
    format!("`ignibyte wf read {}`", words.join(" "))
}

/// How a reason is mended whose own words name no command: one of what `spec` decides, or of
/// the cases that show it. `again` is what comes first once the plan passed.
fn mending(reason: &str, spec: &str, again: &str) -> String {
    let fault = reason.split(' ').next().unwrap_or_default();
    let what = match fault {
        "contradicts" | "unheld" => {
            format!("mend `{spec}`, with a higher `revision` of each decision that changes")
        }
        "misapplied" | "unapplied" => format!(
            "mend the scenario's `cases` in its capability, or the decision in `{spec}` with a \
             higher `revision`"
        ),
        _ => return String::new(),
    };
    format!("; {what}, then `ignibyte wf pass`{again}")
}

/// What each source of a scope says, now and at the base.
type Hashes = BTreeMap<Address, (String, String)>;

/// The digests of each source of `scope` a decision may rest on. One that is behind
/// its files, and the names there are, are none.
fn hashes(root: &Path, sources: &Sources, scope: &Scope) -> Result<Hashes, Error> {
    let mut out = Hashes::new();
    for (address, _) in &scope.required {
        if *address == Address::Inventory || !sources.now.behind(root, address)?.is_empty() {
            continue;
        }
        let versions = sources.versions(address)?;
        let both = (versions.now.hash(address), versions.base.hash(address));
        out.insert(address.clone(), both);
    }
    Ok(out)
}

/// Why a draft of the plan must wait; none when it need not. `making` are the recipes
/// `make:spec` was given.
///
/// # Errors
///
/// What the sources and the record return.
pub(crate) fn waits(root: &Path, making: Option<&[String]>) -> Result<Option<String>, Error> {
    let Some(open) = Open::of(root)?.filter(|open| open.phase == Phase::Plan) else {
        return Ok(None);
    };
    let sources = Sources::of(root, open.run.base())?;
    if making.is_some_and(<[String]>::is_empty) && is_regenerated(root, &open.run)? {
        return Ok(None);
    }
    let events = open.events();
    if !events
        .iter()
        .any(|(_, event)| matches!(event, Event::Read { .. }))
    {
        return Ok(Some(
            "nothing of the app was read for this change; first `ignibyte wf read --for '<what is \
             asked for>' <address>…`, and name each page as it says"
                .to_owned(),
        ));
    }
    let mut gatherer = Gatherer::new(&sources, /* decides_heads */ false)?;
    for address in open::asked(events) {
        gatherer.touch(&address)?;
    }
    let scope = gatherer.scope();
    let instants = instants(events);
    let hashes = hashes(root, &sources, &scope)?;
    let missing: Vec<&Address> = hashes
        .iter()
        .filter(|(address, (now, base))| {
            !came(
                &instants,
                &address.to_string(),
                &[now.clone(), base.clone()],
            )
        })
        .map(|(address, _)| address)
        .collect();
    if missing.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "what this change rests on has not come back yet; {}, and name each page as it says",
        reading(&missing)
    )))
}

/// The files of the app that differ from the base of `run`, less its records, its
/// pages and its plan.
fn built(root: &Path, run: &Run) -> Result<Vec<String>, Error> {
    let mut out = git::changed(root, run.base())?;
    out.retain(|path| matches!(Area::of(path), Area::App | Area::Ruler));
    Ok(out)
}

/// Whether the change so far is a regeneration and nothing else: the model is as it was
/// at the base of `run`, and each file of the app and each scenario that differs is what
/// `regenerate` writes there, or one of those that measure the app that the spec means to
/// change. With no file of the app written, there was none.
fn is_regenerated(root: &Path, run: &Run) -> Result<bool, Error> {
    let mut paths = git::changed(root, run.base())?;
    if built(root, run)?.is_empty() || paths.iter().any(|path| path.starts_with("product/")) {
        return Ok(false);
    }
    paths.retain(|path| matches!(Area::of(path), Area::App | Area::Ruler | Area::Model));
    let replay = replay::replay(root, run.base(), &paths)?;
    for path in &paths {
        let is_named = Area::of(path) == Area::Ruler
            && crate::specs::measures(root, run.name(), path).unwrap_or_default();
        if !replay.taken.contains(path) && !is_named {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Judges what the plan of the open run rests on, at `phase`, which is plan, code or
/// complete.
///
/// # Errors
///
/// What the sources, git and the specs return.
pub(crate) fn judge(root: &Path, phase: Phase) -> Result<Verdict, Error> {
    let mut out = Verdict::default();
    let waits = if phase == Phase::Plan {
        hear::observe(root)?
    } else {
        None
    };
    let Some(open) = Open::of(root)? else {
        return Ok(out);
    };
    let events = open.events();
    let kept = planned(events);
    // A run whose plan passed before its sources were judged is held as it was.
    if phase > Phase::Plan && !kept.iter().any(|proof| proof == PROOF) {
        return Ok(out);
    }
    out.reasons.extend(waits);
    out.proofs.push(PROOF.to_owned());
    let plan = plan::of(root, open.run.name())?;
    let built = built(root, &open.run)?;
    let makes_nothing = plan.decisions.is_empty() && plan.recipes.is_empty();
    if makes_nothing && is_regenerated(root, &open.run)? {
        out.says
            .push("no source required: a regeneration alone".to_owned());
        out.proofs.push(ALONE.to_owned());
        return Ok(out);
    }
    if phase > Phase::Plan && kept.iter().any(|proof| proof == ALONE) {
        out.reasons.push(
            "the plan asked for no source, as a regeneration alone does, and the change is more \
             than one; `ignibyte wf reopen plan --because <why>`"
                .to_owned(),
        );
        return Ok(out);
    }
    let sources = Sources::of(root, open.run.base())?;
    let mut gatherer = Gatherer::new(&sources, plan.says_who)?;
    for address in open::asked(events) {
        gatherer.touch(&address)?;
    }
    gatherer.planned(&plan)?;
    if phase > Phase::Plan {
        gatherer.changed(&built)?;
    }
    let scope = gatherer.scope();
    let judging = Judging {
        phase,
        sources: &sources,
        plan: &plan,
        scope: &scope,
        instants: instants(events),
        hashes: hashes(root, &sources, &scope)?,
        events,
    };
    judging.required(&mut out);
    judging.decisions(&mut out)?;
    judging.scenarios(&mut out)?;
    let applied = applied::agrees(root, phase, &sources, &plan)?;
    out.reasons.extend(applied.reasons);
    let spec = specs::path(open.run.name());
    for reason in &mut out.reasons {
        reason.push_str(&mending(reason, &spec, judging.again()));
    }
    if phase == Phase::Plan && !out.reasons.is_empty() && !hear::is_heard(root)? {
        out.reasons.push(
            "no hook was heard from: `PreToolUse` and `PostToolUse` of `.claude/settings.json` or \
             `.codex/hooks.json` tell what came back, and no command can. `ignibyte regenerate` \
             writes them (`ignibyte make:workflow` in an app that has none); name the ones that \
             change in the spec's `rulers`, trust them in the client, restart or resume the \
             session, and read again"
                .to_owned(),
        );
    }
    if scope.required.is_empty() && plan.decisions.is_empty() {
        out.says.push("no source required".to_owned());
    }
    judging.says(&applied.matched, &mut out)?;
    out.says.extend(applied.review);
    Ok(out)
}

/// How the sources of the open run stand, for whoever asks where it is: what it declared
/// and has not back while it plans, and after that what each decision rests on.
///
/// # Errors
///
/// What the sources and the record return.
pub(crate) fn standing(root: &Path) -> Result<Vec<String>, Error> {
    let Some(open) = Open::of(root)? else {
        return Ok(Vec::new());
    };
    if open.phase > Phase::Plan {
        let verdict = judge(root, Phase::Code)?;
        return Ok(verdict.says.into_iter().chain(verdict.reasons).collect());
    }
    let sources = Sources::of(root, open.run.base())?;
    let mut gatherer = Gatherer::new(&sources, /* decides_heads */ false)?;
    for address in open::asked(open.events()) {
        gatherer.touch(&address)?;
    }
    let instants = instants(open.events());
    let hashes = hashes(root, &sources, &gatherer.scope())?;
    let missing = hashes.iter().filter(|(address, (now, base))| {
        !came(
            &instants,
            &address.to_string(),
            &[now.clone(), base.clone()],
        )
    });
    Ok(missing
        .map(|(address, _)| format!("unreturned {address}"))
        .collect())
}

/// What the last pass of plan in `events` kept.
pub(crate) fn planned(events: &[(String, Event)]) -> &[String] {
    events
        .iter()
        .rev()
        .find_map(|(_, event)| match event {
            Event::Passed {
                phase: Phase::Plan,
                proofs,
                ..
            } => Some(proofs.as_slice()),
            _ => None,
        })
        .unwrap_or_default()
}

/// What a plan is judged by.
#[derive(Debug)]
struct Judging<'run> {
    /// The phase the run is at.
    phase: Phase,
    /// The app's sources.
    sources: &'run Sources,
    /// The plan.
    plan: &'run Plan,
    /// What it must have read.
    scope: &'run Scope,
    /// What the record tells.
    instants: Vec<Instant<&'run str>>,
    /// The digests of what it must have read.
    hashes: Hashes,
    /// The record since the run began.
    events: &'run [(String, Event)],
}

/// A source a decision rests on: which version, and whether that is the base's.
struct Cited {
    /// Its address.
    address: Address,
    /// Its digest.
    hash: String,
    /// Whether it is as the run began from it.
    is_base: bool,
}

impl Judging<'_> {
    /// Whether a decision says what becomes of `address`.
    fn is_decided(&self, address: &Address) -> bool {
        self.plan
            .decisions
            .iter()
            .any(|one| one.because.settles() && one.sources().contains(address))
    }

    /// What comes before a plan is mended; nothing while the run is at its plan.
    fn again(&self) -> &'static str {
        if self.phase == Phase::Plan {
            ""
        } else {
            ", once `ignibyte wf reopen plan --because <why>` opened the plan"
        }
    }

    /// Holds each source of the scope to having come back, and to being decided.
    fn required(&self, out: &mut Verdict) {
        let again = self.again();
        for (address, need) in &self.scope.required {
            let Some((now, base)) = self.hashes.get(address) else {
                continue;
            };
            let versions = [now.clone(), base.clone()];
            let name = address.to_string();
            if !printed(self.events, &name, &versions) {
                out.reasons.push(format!(
                    "unread {name}: the change touches it; {}{again}",
                    reading(&[address])
                ));
            } else if !came(&self.instants, &name, &versions) {
                out.reasons.push(format!(
                    "unreturned {name}: it was printed, and nothing shows that it came back; {} \
                     alone in a call, then name the page as it says{again}",
                    reading(&[address])
                ));
            }
            if *need == Need::Decided && !self.is_decided(address) {
                out.reasons.push(format!(
                    "undecided {name}: a `[[decision]]` of the spec names it in `from`, and says \
                     with `because` whether it `keeps` or `changes` it, or why it is `aside`{again}"
                ));
            }
        }
        for (field, scenarios) in &self.scope.unnamed {
            if !scenarios.iter().any(|one| self.is_decided(one)) {
                let names: Vec<String> = scenarios.iter().map(ToString::to_string).collect();
                out.reasons.push(format!(
                    "undecided {field}: no scenario names it; a decision says which of these \
                     bears on it, or with `aside` that none does: {}",
                    names.join(", ")
                ));
            }
        }
    }

    /// The version of each source `decision` rests on.
    fn cited(&self, decision: &Decision) -> Result<Vec<Cited>, Error> {
        let mut out = Vec::new();
        for address in decision.sources() {
            let versions = self.sources.versions(&address)?;
            let (now, base) = (versions.now.hash(&address), versions.base.hash(&address));
            let is_base = matches!(decision.because, Because::Changes | Because::Absent);
            // A page of `docs/` that explains the change is written after the plan.
            let is_moved = self.phase > Phase::Plan
                && matches!(address, Address::Section(..))
                && !came(
                    &self.instants,
                    &address.to_string(),
                    std::slice::from_ref(&now),
                );
            let is_base = is_base || is_moved;
            out.push(Cited {
                address,
                hash: if is_base { base } else { now },
                is_base,
            });
        }
        Ok(out)
    }

    /// Whether `passage` was there, made by the run, before anyone was told in `version`
    /// that the app had none.
    fn was_made_first(&self, passage: &str, version: &str) -> bool {
        let first = self.instants.iter().find_map(|one| match one {
            Instant::Appeared { draft, form, .. } if *draft == passage && *form == drafts::MADE => {
                Some(true)
            }
            Instant::Returned {
                passage: of,
                version: own,
                ..
            } if *of == passage && *own == version => Some(false),
            Instant::Appeared { .. } | Instant::Returned { .. } => None,
        });
        first == Some(true)
    }

    /// Holds each decision to following what it rests on.
    fn decisions(&self, out: &mut Verdict) -> Result<(), Error> {
        for one in &self.plan.decisions {
            let (name, form) = (drafts::decision(&one.id), one.revision.to_string());
            let place = one.place();
            for cited in self.cited(one)? {
                let address = &cited.address;
                let passage = address.to_string();
                let read = reading(&[address]);
                let found = self.sources.versions(address)?;
                let is_there = found.was_there();
                if one.because == Because::Absent && is_there {
                    out.reasons.push(format!(
                        "contradicts {place}: the app has {passage}, and the decision says it does \
                         not"
                    ));
                }
                let is_gone = matches!(found.now, Found::Absent(_));
                if matches!(one.because, Because::Keeps) && is_gone {
                    out.reasons.push(format!(
                        "contradicts {place}: the app has no {passage} to keep"
                    ));
                }
                let stands =
                    rustal_wf::standpoint(&self.instants, &name, &form, &passage, &cited.hash);
                let mend = format!(
                    "{read}, name the page as it says, then correct the decision and raise its \
                     `revision`"
                );
                let is_after_made = one.because == Because::Absent
                    && one.revision == 1
                    && self.was_made_first(&passage, &cited.hash);
                let why = match stands {
                    Standpoint::Stands if is_after_made => {
                        ("late", "it was made before the app was known to have none")
                    }
                    Standpoint::Stands => continue,
                    Standpoint::Unreturned => (
                        "unreturned",
                        "it did not come back to the sitting that decided",
                    ),
                    Standpoint::Late => ("late", "it came back after the decision was written"),
                    Standpoint::Stale => (
                        "stale",
                        "it says something else now than when it was decided on",
                    ),
                    Standpoint::Outside => (
                        "outside",
                        "no call of one agent wrote the decision, so it is taken for an \
                         intervention",
                    ),
                };
                let (fault, why) = why;
                out.reasons
                    .push(format!("{fault} {place} {passage}: {why}; {mend}"));
            }
        }
        Ok(())
    }

    /// Holds each scenario the run drafted, that a decision holds, to following what
    /// the decision rests on.
    fn scenarios(&self, out: &mut Verdict) -> Result<(), Error> {
        for address in scope::drafted(self.sources)? {
            let Address::Scenario(capability, id) = &address else {
                continue;
            };
            let name = address.to_string();
            let form = self.sources.now.find(&address)?.hash(&address);
            let holding = self.plan.decisions.iter().filter(|one| {
                one.scenarios()
                    .any(|(of, held)| of == capability && held == id)
            });
            let mut said: Vec<String> = Vec::new();
            for one in holding {
                for cited in self.cited(one)? {
                    let passage = cited.address.to_string();
                    let (fault, why) = match rustal_wf::standpoint(
                        &self.instants,
                        &name,
                        &form,
                        &passage,
                        &cited.hash,
                    ) {
                        Standpoint::Late => ("late", "it was drafted before"),
                        Standpoint::Outside => ("outside", "no call of one agent wrote it, for"),
                        Standpoint::Stands | Standpoint::Unreturned | Standpoint::Stale => {
                            continue;
                        }
                    };
                    said.push(format!(
                        "{fault} {name}: {why} {passage}, which `{}` rests on; write it again, to \
                         say what the passage settled",
                        one.id
                    ));
                }
            }
            out.reasons.extend(said.into_iter().next());
        }
        Ok(())
    }

    /// Says what each decision rests on, how those that were made again began, and what
    /// was listed and not read; and what of it the pass keeps.
    fn says(&self, matched: &BTreeSet<String>, out: &mut Verdict) -> Result<(), Error> {
        for one in &self.plan.decisions {
            let place = one.place();
            for cited in self.cited(one)? {
                let (address, hash) = (&cited.address, &cited.hash);
                let end = if matched.contains(&format!("{} {address}", one.id)) {
                    ", cases match"
                } else {
                    ""
                };
                out.says
                    .push(format!("{place} {address} returned, cited{end}"));
                let version = if cited.is_base { "base" } else { "now" };
                out.proofs
                    .push(format!("{SOURCE}{place} {version} {hash} {address}"));
            }
            out.says.extend(self.mended(one)?);
        }
        let listed = self.scope.listed.iter();
        out.says.extend(listed.map(|(address, about)| {
            format!("for review: {address} was listed by its name and not read: {about}")
        }));
        Ok(())
    }

    /// How `decision` was first made, when it was made again.
    fn mended(&self, decision: &Decision) -> Result<Option<String>, Error> {
        let name = drafts::decision(&decision.id);
        let first = self.instants.iter().find_map(|one| match one {
            Instant::Appeared { draft, form, .. } if *draft == name => Some(*form),
            _ => None,
        });
        let now = decision.revision.to_string();
        let Some(first) = first.filter(|first| *first != now) else {
            return Ok(None);
        };
        let mut worst = None;
        for cited in self.cited(decision)? {
            let passage = cited.address.to_string();
            let is_after_made =
                decision.because == Because::Absent && self.was_made_first(&passage, &cited.hash);
            let said =
                match rustal_wf::standpoint(&self.instants, &name, first, &passage, &cited.hash) {
                    Standpoint::Stands if is_after_made => "first decided late",
                    Standpoint::Stands => continue,
                    Standpoint::Late => "first decided late",
                    Standpoint::Unreturned => "first decided with no return",
                    Standpoint::Stale => "first decided on another version",
                    Standpoint::Outside => "first written by no call of one agent",
                };
            worst.get_or_insert(said);
        }
        let how = worst.unwrap_or("decided again");
        Ok(Some(format!("{}, revision {now}, {how}", decision.id)))
    }
}

/// The commands of `plan`.
pub(super) fn commands(plan: &Plan) -> Vec<Command> {
    let recipes = plan.recipes.iter();
    recipes.filter_map(|text| Command::read(text)).collect()
}
