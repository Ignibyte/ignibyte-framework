//! What a change must have read, and what of it must be decided: what was asked
//! for, what the spec and the diff show, and what those lead to. The rest that
//! bears a name in common is listed by its name.

use std::path::Path;

use crate::entity::Spec;
use crate::error::Error;
use crate::knowledge::address::Address;
use crate::knowledge::address::Kind;
use crate::knowledge::address::PAGE;
use crate::knowledge::command_line::Command;
use crate::knowledge::plan::Plan;
use crate::knowledge::source;
use crate::knowledge::source::Found;
use crate::knowledge::source::Tree;
use crate::product::Capability;
use crate::product::Scenario;
use crate::rules;

/// The shortest word of a field's name that says which field is meant, when the
/// name has others.
const TELLS: usize = 4;

/// The app as it is, beside what it was when the run began.
#[derive(Clone, Debug)]
pub(crate) struct Sources {
    /// The app's files on disk.
    pub(crate) now: Tree,
    /// Those of the commit the run began from.
    pub(crate) base: Tree,
}

/// What stands at an address, now and at the base.
#[derive(Clone, Debug)]
pub(crate) struct Versions {
    /// Now. What the run itself drafted in `product/` is no source, so there it is
    /// as the base has it.
    pub(crate) now: Found,
    /// At the base.
    pub(crate) base: Found,
}

impl Versions {
    /// What there is to print, the present first, each with whether it is the
    /// base's alone.
    pub(crate) fn both(&self) -> Vec<(&Found, bool)> {
        if self.now == self.base {
            vec![(&self.now, false)]
        } else {
            vec![(&self.now, false), (&self.base, true)]
        }
    }

    /// Whether the app had it when the run began.
    pub(crate) const fn was_there(&self) -> bool {
        matches!(self.base, Found::Here(_))
    }
}

impl Sources {
    /// The sources of the run that began from the commit `base` of the app at
    /// `root`.
    ///
    /// # Errors
    ///
    /// What [`Tree::of`] returns.
    pub(crate) fn of(root: &Path, base: &str) -> Result<Self, Error> {
        Ok(Self {
            now: Tree::new(root),
            base: Tree::of(root, base)?,
        })
    }

    /// What stands at `address`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when it is not known, now or at the base, and for a guard the
    /// entity has at neither.
    pub(crate) fn versions(&self, address: &Address) -> Result<Versions, Error> {
        let base = self.base.find(address)?;
        // A file that does not read is not known, a draft of the run's own too.
        let now = self.now.find(address)?;
        let is_none = |found: &Found| matches!(found, Found::Absent(_));
        if let Address::Guard(name, nth) = address
            && is_none(&now)
            && is_none(&base)
        {
            let entity = Address::Entity(name.clone());
            if !is_none(&self.now.find(&entity)?) || !is_none(&self.base.find(&entity)?) {
                return Err(Error::Refused(format!(
                    "the entity `{name}` has no guard {nth}"
                )));
            }
        }
        let is_draft = address.is_model() && is_none(&base);
        let now = if is_draft { base.clone() } else { now };
        // The names there are differ while the thing is absent from both.
        if matches!((&now, &base), (Found::Absent(_), Found::Absent(_))) {
            return Ok(Versions {
                base: now.clone(),
                now,
            });
        }
        Ok(Versions { now, base })
    }
}

/// What is asked of a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Need {
    /// That it came back.
    Returned,
    /// That a decision says what becomes of it, too.
    Decided,
}

/// What a change must have read.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope {
    /// Each source, the ones asked for first.
    pub(crate) required: Vec<(Address, Need)>,
    /// Fields no scenario names, each with the scenarios of its form: one decision
    /// says which bears.
    pub(crate) unnamed: Vec<(Address, Vec<Address>)>,
    /// What else is of the same entities: a name, and what it is.
    pub(crate) listed: Vec<(Address, String)>,
}

/// Gathers a [`Scope`].
#[derive(Debug)]
pub(crate) struct Gatherer<'run> {
    /// The sources.
    sources: &'run Sources,
    /// The entities at the base.
    entities: Vec<(String, Spec)>,
    /// The capabilities at the base.
    capabilities: Vec<Capability>,
    /// Whether the spec answers who sees or changes, so that an entity's head is
    /// decided.
    decides_heads: bool,
    /// What was gathered.
    scope: Scope,
}

impl<'run> Gatherer<'run> {
    /// One that has nothing yet.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when a spec of the base is refused.
    pub(crate) fn new(sources: &'run Sources, decides_heads: bool) -> Result<Self, Error> {
        let capabilities = sources.base.capabilities()?;
        Ok(Self {
            sources,
            entities: sources.base.entities()?,
            capabilities: capabilities.into_iter().map(|(_, one)| one).collect(),
            decides_heads,
            scope: Scope::default(),
        })
    }

    /// What was gathered.
    pub(crate) fn scope(self) -> Scope {
        let mut scope = self.scope;
        let required = &scope.required;
        scope
            .listed
            .retain(|(listed, _)| required.iter().all(|(one, _)| one != listed));
        scope.listed.sort();
        scope.listed.dedup();
        scope
    }

    /// Asks for `address`, once, at the most that was ever asked of it.
    fn need(&mut self, address: Address, need: Need) {
        let mut required = self.scope.required.iter_mut();
        match required.find(|(one, _)| *one == address) {
            Some((_, had)) => *had = need.max(*had),
            None => self.scope.required.push((address, need)),
        }
    }

    /// Whether `address` is asked for already.
    fn has(&self, address: &Address) -> bool {
        self.scope.required.iter().any(|(one, _)| one == address)
    }

    /// The entity `name` as the base has it, with its file.
    fn entity(&self, name: &str) -> Option<(String, Spec)> {
        let found = self.entities.iter().find(|(_, one)| one.name == name);
        found.cloned()
    }

    /// Asks for `address` and what it leads to.
    ///
    /// # Errors
    ///
    /// What the sources return.
    pub(crate) fn touch(&mut self, address: &Address) -> Result<(), Error> {
        match address {
            Address::Inventory
            | Address::Section(..)
            | Address::Recipe(_)
            | Address::Scenario(..)
            | Address::Thing(..) => self.need(address.clone(), Need::Returned),
            Address::Page(page) => {
                for section in self.sources.now.sections()? {
                    if section.page == *page {
                        let one = Address::Section(section.page, section.title);
                        self.need(one, Need::Returned);
                    }
                }
            }
            Address::Entity(name) => self.touch_entity(address, name)?,
            Address::Field(name, field) => self.touch_field(address, name, field)?,
            Address::Guard(name, _) => {
                self.need(address.clone(), Need::Decided);
                self.touch_entity(&Address::Entity(name.clone()), name)?;
            }
            Address::Capability(name) => self.touch_capability(address, name)?,
            Address::Rule(_) => {
                let need = if self.sources.versions(address)?.was_there() {
                    Need::Decided
                } else {
                    Need::Returned
                };
                self.need(address.clone(), need);
            }
        }
        Ok(())
    }

    /// Asks for the entity `name`: its head, its guards and what is written of it.
    fn touch_entity(&mut self, address: &Address, name: &str) -> Result<(), Error> {
        if self.has(address) {
            return Ok(());
        }
        let Some((file, entity)) = self.entity(name) else {
            self.need(address.clone(), Need::Returned);
            return Ok(());
        };
        let need = if self.decides_heads {
            Need::Decided
        } else {
            Need::Returned
        };
        self.need(address.clone(), need);
        for nth in 1..=entity.guards.len() {
            self.need(Address::Guard(name.to_owned(), nth), Need::Returned);
        }
        for section in self.sources.now.sections()? {
            if section.names(&file) {
                let one = Address::Section(section.page, section.title);
                self.need(one, Need::Returned);
            }
        }
        let using = self.using(name);
        self.scope.listed.extend(using.into_iter().map(|one| {
            (
                Address::Capability(one.name.clone()),
                one.about().to_owned(),
            )
        }));
        Ok(())
    }

    /// The capabilities that use the entity `name`.
    fn using(&self, name: &str) -> Vec<Capability> {
        let thing = format!("entity:{name}");
        let all = self.capabilities.iter();
        all.filter(|one| one.uses.contains(&thing))
            .cloned()
            .collect()
    }

    /// Asks for the field `field` of the entity `name`, and the scenarios that tell
    /// of it.
    fn touch_field(&mut self, address: &Address, name: &str, field: &str) -> Result<(), Error> {
        let asked = self.scope.required.iter().find(|(one, _)| one == address);
        if asked.is_some_and(|(_, need)| *need == Need::Decided) {
            return Ok(());
        }
        let head = Address::Entity(name.to_owned());
        let entity = self.entity(name);
        let of = entity
            .as_ref()
            .and_then(|(_, one)| Some((one, one.field(field)?)));
        let Some((entity, spec)) = of else {
            self.need(address.clone(), Need::Returned);
            return self.touch_entity(&head, name);
        };
        self.need(address.clone(), Need::Decided);
        self.touch_entity(&head, name)?;
        let guards = entity.guards.iter().enumerate();
        for (index, guard) in guards {
            if guard.field == field {
                let nth = index.saturating_add(1);
                self.need(Address::Guard(name.to_owned(), nth), Need::Decided);
            }
        }
        let called = format!("{field} {}", spec.called(field));
        self.touch_scenarios(address, &entity.table, name, &called);
        Ok(())
    }

    /// Asks for each refusal and edge of the form of the table `table` that names a
    /// field by a word of `called`, or for all of them when none does.
    fn touch_scenarios(&mut self, address: &Address, table: &str, name: &str, called: &str) {
        let forms = ["create", "edit"].map(|page| format!("{PAGE}:{table}/{page}"));
        let using = self.using(name);
        let mut own: Vec<&Capability> = using
            .iter()
            .filter(|one| one.uses.iter().any(|thing| forms.contains(thing)))
            .collect();
        if own.is_empty() {
            own = using.iter().collect();
        }
        let words: Vec<&str> = called
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        let mut telling = words.clone();
        telling.retain(|word| word.chars().count() >= TELLS);
        let telling = if telling.is_empty() { words } else { telling };
        let mut named = Vec::new();
        let mut others = Vec::new();
        for one in own {
            let scenarios = one.scenarios.iter().filter(|one| !one.is_primary());
            for scenario in scenarios {
                let at = Address::Scenario(one.name.clone(), scenario.id.clone());
                if telling.iter().any(|word| tells(scenario, word)) {
                    named.push(at);
                } else {
                    others.push((at, scenario.outcome.clone()));
                }
            }
        }
        if named.is_empty() && !others.is_empty() {
            let all: Vec<Address> = others.into_iter().map(|(at, _)| at).collect();
            for at in &all {
                self.need(at.clone(), Need::Returned);
            }
            self.scope.unnamed.push((address.clone(), all));
            return;
        }
        for at in named {
            self.need(at, Need::Decided);
        }
        self.scope.listed.extend(others);
    }

    /// Asks for the capability `name`: what it is, its scenarios and its rules, as
    /// the base has them, and what it uses.
    fn touch_capability(&mut self, address: &Address, name: &str) -> Result<(), Error> {
        if self.has(address) {
            return Ok(());
        }
        self.need(address.clone(), Need::Returned);
        let mut found = self.capabilities.iter();
        let found = found.find(|one| one.name == name).cloned();
        if let Some(one) = &found {
            for scenario in &one.scenarios {
                let at = Address::Scenario(one.name.clone(), scenario.id.clone());
                self.need(at, Need::Returned);
            }
            for rule in &one.rules {
                self.touch(&Address::Rule(rule.clone()))?;
            }
        }
        let now = self.sources.now.capabilities()?;
        let now = now.into_iter().map(|(_, one)| one);
        let uses: Vec<String> = now
            .chain(found)
            .filter(|one| one.name == name)
            .flat_map(|one| one.uses)
            .collect();
        for thing in uses {
            if let Ok(thing @ (Address::Entity(_) | Address::Thing("action" | PAGE, _))) =
                Address::parse(&thing)
            {
                self.touch(&thing)?;
            }
        }
        Ok(())
    }

    /// Asks for what `plan` and the files of `product/` that differ from the base
    /// show.
    ///
    /// # Errors
    ///
    /// What the sources return.
    pub(crate) fn planned(&mut self, plan: &Plan) -> Result<(), Error> {
        for name in &plan.capabilities {
            self.touch(&Address::Capability(name.clone()))?;
        }
        for one in drafted(self.sources)? {
            match &one {
                Address::Capability(_) => self.touch(&one)?,
                // A new rule is the run's own.
                Address::Rule(_) if self.sources.versions(&one)?.was_there() => {
                    self.touch(&one)?;
                }
                Address::Scenario(capability, id) => {
                    for field in tried(self.sources, capability, id)? {
                        self.touch(&field)?;
                    }
                }
                _ => {}
            }
        }
        let commands: Vec<Command> = plan
            .recipes
            .iter()
            .filter_map(|text| Command::read(text))
            .collect();
        for command in &commands {
            self.touch_command(command)?;
        }
        Ok(())
    }

    /// Asks for what `command` makes, and what it makes it on.
    fn touch_command(&mut self, command: &Command) -> Result<(), Error> {
        self.touch(&Address::Recipe(command.verb.clone()))?;
        if let Some(address) = made(command) {
            self.touch(&address)?;
        }
        for name in command.entities() {
            self.touch(&Address::Entity(name.to_owned()))?;
            let Some((_, entity)) = self.entity(name) else {
                continue;
            };
            for field in command.writes() {
                if entity.field(field).is_some() {
                    self.touch(&Address::Field(name.to_owned(), field.to_owned()))?;
                }
            }
            for field in command.shows() {
                if entity.field(field).is_some() {
                    let one = Address::Field(name.to_owned(), field.to_owned());
                    self.need(one, Need::Returned);
                }
            }
        }
        Ok(())
    }

    /// Asks for the thing each of `paths`, files that differ from the base, belongs
    /// to, and for the fields and guards that differ in an entity's.
    ///
    /// # Errors
    ///
    /// What the sources return.
    pub(crate) fn changed(&mut self, paths: &[String]) -> Result<(), Error> {
        for path in paths {
            if let Some(address) = self.sources.base.owner(path)? {
                self.touch(&address)?;
                if let Address::Entity(name) = &address {
                    self.touch_differing(name)?;
                }
            }
            self.touch_written(path)?;
        }
        Ok(())
    }

    /// Asks for each field and guard of the entity `name` that is not as at the base.
    fn touch_differing(&mut self, name: &str) -> Result<(), Error> {
        let Some((_, entity)) = self.entity(name) else {
            return Ok(());
        };
        let fields = entity
            .fields
            .iter()
            .map(|(field, _)| Address::Field(name.to_owned(), field.clone()));
        let guards = (1..=entity.guards.len()).map(|nth| Address::Guard(name.to_owned(), nth));
        let parts: Vec<Address> = fields.chain(guards).collect();
        for one in parts {
            let versions = self.sources.versions(&one)?;
            // By its text: a line put above a field moves it, and changes nothing of it.
            if versions.now.hash(&one) != versions.base.hash(&one) {
                self.touch(&one)?;
            }
        }
        Ok(())
    }

    /// Asks for the entities, and their fields, that the spec at `path` names: an
    /// action the change made, say.
    fn touch_written(&mut self, path: &str) -> Result<(), Error> {
        let is_spec = Path::new(path).extension().is_some_and(|end| end == "toml");
        if !is_spec || path.contains("entities/") {
            return Ok(());
        }
        let text = self.sources.now.text(path)?;
        let Ok(spec) = toml::from_str::<toml::Table>(&text) else {
            return Ok(());
        };
        let one = ["on", "entity"].into_iter();
        let mut names: Vec<&str> = one.filter_map(|key| spec.get(key)?.as_str()).collect();
        if let Some(writes) = spec.get("writes").and_then(toml::Value::as_array) {
            names.extend(writes.iter().filter_map(toml::Value::as_str));
        }
        for name in names {
            let Some((_, entity)) = self.entity(name) else {
                continue;
            };
            self.touch(&Address::Entity(name.to_owned()))?;
            for key in ["fields", "sets"] {
                let Some(fields) = spec.get(key).and_then(toml::Value::as_table) else {
                    continue;
                };
                let known = fields.keys().filter(|one| entity.field(one).is_some());
                for field in known {
                    self.touch(&Address::Field(name.to_owned(), field.clone()))?;
                }
            }
        }
        Ok(())
    }
}

/// Whether `scenario` names a thing by `word`.
fn tells(scenario: &Scenario, word: &str) -> bool {
    [&scenario.id, &scenario.starts, &scenario.outcome]
        .into_iter()
        .chain(&scenario.steps)
        .any(|text| source::shares(text, word))
}

/// The address of what `command` makes; none when it makes nothing with a name.
pub(crate) fn made(command: &Command) -> Option<Address> {
    let kind = command.verb.strip_prefix("make:")?;
    let name = command.name.clone()?;
    Some(match kind {
        "entity" => Address::Entity(name),
        "capability" => Address::Capability(name),
        "rule" => Address::Rule(name),
        "list" | "form" | "members" | "dashboard" | PAGE => {
            Address::Thing(PAGE, rules::snake(&name).replace('_', "-"))
        }
        _ => Address::Thing(Kind::of(kind)?.name, name),
    })
}

/// What the run has drafted in `product/`: each capability, scenario and rule that
/// is not as at the base.
///
/// # Errors
///
/// [`Error::Specs`] when a file is refused.
pub(crate) fn drafted(sources: &Sources) -> Result<Vec<Address>, Error> {
    let mut out = Vec::new();
    for (_, one) in sources.now.capabilities()? {
        let whole = Address::Capability(one.name.clone());
        let mut own = Vec::new();
        for scenario in &one.scenarios {
            let at = Address::Scenario(one.name.clone(), scenario.id.clone());
            if differs(sources, &at)? {
                own.push(at);
            }
        }
        if !own.is_empty() || differs(sources, &whole)? {
            out.push(whole);
            out.extend(own);
        }
    }
    for (_, one) in sources.now.rules()? {
        let at = Address::Rule(one.name);
        if differs(sources, &at)? {
            out.push(at);
        }
    }
    Ok(out)
}

/// Whether what the app has at `address` is not what the base has.
fn differs(sources: &Sources, address: &Address) -> Result<bool, Error> {
    let now = sources.now.find(address)?;
    Ok(now.hash(address) != sources.base.find(address)?.hash(address))
}

/// The fields whose values the scenario `id` of `capability` tries.
fn tried(sources: &Sources, capability: &str, id: &str) -> Result<Vec<Address>, Error> {
    let all = sources.now.capabilities()?;
    let cases = all
        .iter()
        .filter(|(_, one)| one.name == capability)
        .flat_map(|(_, one)| &one.scenarios)
        .filter(|one| one.id == id)
        .flat_map(|one| &one.cases);
    Ok(cases
        .filter_map(|case| case.field.split_once('/'))
        .map(|(entity, field)| Address::Field(entity.to_owned(), field.to_owned()))
        .collect())
}
