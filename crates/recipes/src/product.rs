//! The product model: what the app is for, in `product/`. The `product`
//! recipe writes the promise, `capability` one thing the product does with
//! its scenarios, and `rule` one sentence the product keeps. Each file is a
//! seam. `ignibyte trace` holds the model to the app; what is refused here
//! is a file that is not the format.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::engine::{self, Mode, Planned};
use crate::entity;
use crate::error::Error;
use crate::helpers;
use crate::knowledge;
use crate::record::{self, Record};
use crate::render;
use crate::role;
use crate::rules;
use crate::scenarios;
use crate::shell;
use crate::surface::Item;
use crate::trace;
use crate::workflow::git;

/// The file that says what the product is for.
pub(crate) const FILE: &str = "product/product.toml";

/// The folder of the capabilities.
const CAPABILITIES: &str = "product/capabilities";

/// The folder of the rules.
const RULES: &str = "product/rules";

/// What a capability's or a rule's file name ends in.
const SUFFIX: &str = ".toml";

/// The longest name a capability, a scenario or a rule has.
const LONGEST: usize = 60;

/// The kinds of thing a capability uses, as the surface names them.
pub(crate) const KINDS: [&str; 8] = [
    "action", "block", "command", "entity", "feed", "job", "page", "route",
];

/// The kind of a role, which a capability has as its `actor` and never uses,
/// and which may be untold.
pub(crate) const ROLE: &str = "role";

/// What opens the name of a scenario in a rule's `held_by`.
pub(crate) const SCENARIO: &str = "scenario:";

/// What a new app has that is no product's to tell, and why.
const UNTOLD: [(&str, &str); 10] = [
    (
        "page:error",
        "what a visitor sees when a page is missing or fails",
    ),
    ("route:GET /{fallback}", "answers 404 for an unknown path"),
    (
        "route:GET /api/version",
        "Laravel's starter answers its version there",
    ),
    (
        "page:error-public",
        "what a visitor sees when a page for anyone is missing or fails",
    ),
    (
        "page:error-print",
        "what a visitor sees when a page to print is missing or fails",
    ),
    (
        "page:welcome",
        "the home page as a new app has it, which says nothing of the product yet",
    ),
    ("page:sign-in", "where a user of any capability signs in"),
    ("route:POST /sign-out", "signs a user out, from every page"),
    ("page:account", "what the app knows of who is signed in"),
    (
        "command:user:create",
        "gives a user an account, from the server's command line",
    ),
];

/// How many of them every app has: the rest are told when its surface has them.
const ALWAYS: usize = 3;

/// What the product is for.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Product {
    /// One sentence: what it does for whom it is for.
    promise: String,
    /// Who it is for.
    audience: String,
    /// What it will not do, one line each.
    #[serde(default)]
    never: Vec<String>,
    /// What the app has and no capability uses.
    #[serde(default)]
    pub(crate) untold: Vec<Untold>,
}

/// A thing of the app's that no capability uses.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Untold {
    /// Its kind and its name: `page:error`.
    #[serde(rename = "use")]
    pub(crate) thing: String,
    /// Why no capability uses it.
    reason: String,
}

/// One thing the product does.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capability {
    /// A verb and a noun: `finish-task`.
    pub(crate) name: String,
    /// One line saying what it is for.
    about: String,
    /// Who does it.
    actor: Actor,
    /// What of the app it uses, each a kind and a name: `page:open-tasks`.
    pub(crate) uses: Vec<String>,
    /// The rules it keeps, by name.
    #[serde(default)]
    pub(crate) rules: Vec<String>,
    /// Its cases.
    #[serde(default, rename = "scenario")]
    pub(crate) scenarios: Vec<Scenario>,
}

/// Who does what a capability is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(from = "String")]
enum Actor {
    /// Anyone, signed in or not.
    Anyone,
    /// A signed-in user.
    User,
    /// The app itself: a command, a schedule or a job.
    System,
    /// A user of one role of the app's, by its name.
    Role(String),
}

/// One case of a capability.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scenario {
    /// Its name, which no other of the capability has.
    pub(crate) id: String,
    /// What it shows.
    kind: Shows,
    /// Where it starts: a path, or a state of the app.
    pub(crate) starts: String,
    /// What is done, in order.
    pub(crate) steps: Vec<String>,
    /// What is then true.
    pub(crate) outcome: String,
    /// The values it tries of a field with a bound, and what becomes of each.
    #[serde(default)]
    pub(crate) cases: Vec<Case>,
    /// Whether its steps move the app's clock, so that it runs on a server of its own. It
    /// says how the scenario is run, not what it promises: a spec's record has none of it.
    #[serde(default)]
    pub(crate) clock: bool,
}

/// One value a scenario tries.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Case {
    /// The field, by its entity: `Locker/deposit`.
    pub(crate) field: String,
    /// The value, as it is typed.
    pub(crate) value: String,
    /// What becomes of it.
    pub(crate) then: Then,
}

/// What becomes of a value that is posted.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Then {
    /// It is saved.
    Accepted,
    /// It is refused, and nothing is saved.
    Refused,
}

impl Then {
    /// Its name in a file.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Refused => "refused",
        }
    }
}

/// What a scenario shows.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Shows {
    /// The capability doing what it is for.
    Primary,
    /// The app saying no.
    Refusal,
    /// What happens at a limit.
    Edge,
}

/// One sentence the product keeps.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    /// Its noun: `own-tasks`.
    pub(crate) name: String,
    /// The rule.
    pub(crate) says: String,
    /// The scenario that shows it: `scenario:<capability>/<id>`.
    pub(crate) held_by: String,
}

/// The whole model.
#[derive(Debug)]
pub(crate) struct Model {
    /// What the product is for.
    pub(crate) product: Product,
    /// Each capability, with its file.
    pub(crate) capabilities: Vec<(String, Capability)>,
    /// Each rule, with its file.
    pub(crate) rules: Vec<(String, Rule)>,
}

/// What `make:product` was given.
#[derive(Debug)]
pub(crate) struct ProductArguments<'given> {
    /// `--promise`.
    pub(crate) promise: &'given str,
    /// `--audience`.
    pub(crate) audience: &'given str,
    /// Each `--never`.
    pub(crate) never: Vec<String>,
}

/// What `make:capability` was given.
#[derive(Debug)]
pub(crate) struct CapabilityArguments<'given> {
    /// The capability.
    pub(crate) name: &'given str,
    /// `--about`.
    pub(crate) about: &'given str,
    /// `--actor`; a user when left out.
    pub(crate) actor: Option<&'given str>,
    /// Each `--use`.
    pub(crate) uses: Vec<String>,
    /// Each `--rule`.
    pub(crate) rules: Vec<String>,
    /// `--scenario`, the primary one's id; the capability's name when left
    /// out.
    pub(crate) scenario: Option<&'given str>,
    /// `--starts`.
    pub(crate) starts: &'given str,
    /// Each `--step`.
    pub(crate) steps: Vec<String>,
    /// `--outcome`.
    pub(crate) outcome: &'given str,
}

/// Whether `text` is one line that says something.
pub(crate) fn says(text: &str) -> bool {
    !text.trim().is_empty() && !text.chars().any(char::is_control)
}

/// Whether `text` is one line a scenario may have.
fn fits(text: &str) -> bool {
    says(text) && text.chars().count() <= scenarios::LINE
}

/// Whether `text` is words of lower-case letters and digits joined by `-`,
/// the first starting with a letter, and at least `words` of them.
pub(crate) fn is_kebab(text: &str, words: usize) -> bool {
    let word = |word: &str| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    text.len() <= LONGEST
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text.split('-').all(word)
        && text.split('-').count() >= words
}

/// What `things`, each one of `kinds` and a name, are refused for.
fn misnamed(things: &[&str], kinds: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, thing) in things.iter().enumerate() {
        let known = thing
            .split_once(':')
            .is_some_and(|(kind, name)| kinds.contains(&kind) && says(name));
        if !known {
            out.push(format!(
                "`{thing}` is not a thing of the app's: a kind and a name as `surface.jsonl` has \
                 them, such as `page:open-tasks`, `route:DELETE /tasks/{{id}}` or \
                 `command:digests:send`; the kinds are {}",
                kinds
                    .iter()
                    .map(|kind| format!("`{kind}`"))
                    .collect::<Vec<String>>()
                    .join(", ")
            ));
        } else if things.iter().take(nth).any(|earlier| earlier == thing) {
            out.push(format!("`{thing}` is given twice"));
        }
    }
    out
}

impl Product {
    /// What in the file is refused, one line each.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !says(&self.promise) {
            out.push("the product needs `promise`, one line saying what it does".to_owned());
        }
        if !says(&self.audience) {
            out.push("the product needs `audience`, one line saying who it is for".to_owned());
        }
        if !self.never.iter().all(|line| says(line)) {
            out.push("each `never` is one line saying what the product will not do".to_owned());
        }
        let untold: Vec<&str> = self.untold.iter().map(|one| one.thing.as_str()).collect();
        out.extend(misnamed(&untold, &[&KINDS[..], &[ROLE]].concat()));
        let mute = self.untold.iter().filter(|one| !says(&one.reason));
        for one in mute {
            out.push(format!(
                "`{}` is untold and has no `reason`, one line saying why no capability uses it",
                one.thing
            ));
        }
        out
    }

    /// The file's text.
    fn text(&self) -> String {
        let mut out = format!(
            "promise = {}\naudience = {}\n{}",
            entity::quote(&self.promise),
            entity::quote(&self.audience),
            entity::array("never", &self.never)
        );
        for one in &self.untold {
            out.push_str(&format!(
                "\n[[untold]]\nuse = {}\nreason = {}\n",
                entity::quote(&one.thing),
                entity::quote(&one.reason)
            ));
        }
        out
    }
}

impl Actor {
    /// The actor as a file names it.
    fn name(&self) -> &str {
        match self {
            Self::Anyone => "anyone",
            Self::User => "user",
            Self::System => "system",
            Self::Role(name) => name,
        }
    }
}

/// What is none of the three is a role's name: `ignibyte trace` holds it to
/// the app's roles.
impl From<String> for Actor {
    fn from(name: String) -> Self {
        match name.as_str() {
            "anyone" => Self::Anyone,
            "user" => Self::User,
            "system" => Self::System,
            _ => Self::Role(name),
        }
    }
}

impl Shows {
    /// The kind as a file names it.
    const fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Refusal => "refusal",
            Self::Edge => "edge",
        }
    }
}

impl Scenario {
    /// Whether it shows the capability doing what it is for.
    pub(crate) fn is_primary(&self) -> bool {
        self.kind == Shows::Primary
    }

    /// What in the scenario is refused, one line each.
    fn problems(&self) -> Vec<String> {
        let id = &self.id;
        let mut out = Vec::new();
        if !is_kebab(id, 1) {
            out.push(format!(
                "`{id}` is not a scenario's id: lower-case words joined by `-`"
            ));
        }
        for (key, text) in [("starts", &self.starts), ("outcome", &self.outcome)] {
            if !fits(text) {
                out.push(format!(
                    "the scenario `{id}` needs `{key}`, one line of at most {} characters",
                    scenarios::LINE
                ));
            }
        }
        if self.steps.is_empty() || !self.steps.iter().all(|step| fits(step)) {
            out.push(format!(
                "the scenario `{id}` needs `steps`, each one line of at most {} characters \
                 saying what is done",
                scenarios::LINE
            ));
        }
        for case in &self.cases {
            let is_field = case
                .field
                .split_once('/')
                .is_some_and(|(entity, field)| rules::is_pascal(entity) && rules::is_snake(field));
            if !is_field || !says(&case.value) {
                out.push(format!(
                    "a case of the scenario `{id}` has the field `{}` and the value `{}`: it names \
                     an entity's field, as `Locker/deposit`, and the value as it is typed",
                    case.field, case.value
                ));
            }
        }
        out
    }
}

impl Record for Capability {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !is_kebab(&self.name, 2) {
            out.push(format!(
                "`{}` is not a capability's name: a verb and a noun in lower case joined by \
                 `-`, as `finish-task`",
                self.name
            ));
        }
        if !says(&self.about) {
            out.push("a capability needs `about`, one line saying what it is for".to_owned());
        }
        if let Some(name) = self.role().filter(|name| !is_kebab(name, 1)) {
            out.push(format!(
                "the actor `{name}` is none: who does it is `anyone`, `user`, `system` or a role, in \
                 lower case joined by `-`, as `sales-manager`"
            ));
        }
        if self.uses.is_empty() {
            out.push("a capability needs `uses`, what of the app it uses".to_owned());
        }
        let uses: Vec<&str> = self.uses.iter().map(String::as_str).collect();
        out.extend(misnamed(&uses, &KINDS));
        for (nth, rule) in self.rules.iter().enumerate() {
            if !is_kebab(rule, 1) {
                out.push(format!("`{rule}` is not a rule's name"));
            } else if self.rules.iter().take(nth).any(|earlier| earlier == rule) {
                out.push(format!("the rule `{rule}` is given twice"));
            }
        }
        if !self.scenarios.iter().any(Scenario::is_primary) {
            out.push("a capability needs a scenario whose `kind` is `primary`".to_owned());
        }
        for (nth, scenario) in self.scenarios.iter().enumerate() {
            let mut earlier = self.scenarios.iter().take(nth);
            if earlier.any(|other| other.id == scenario.id) {
                out.push(format!("the scenario `{}` is given twice", scenario.id));
            }
            out.extend(scenario.problems());
        }
        out
    }
}

impl Capability {
    /// One line saying what it is for.
    pub(crate) fn about(&self) -> &str {
        &self.about
    }

    /// Each scenario it has, by `<capability>/<id>`.
    pub(crate) fn addresses(&self) -> impl Iterator<Item = String> {
        let ids = self.scenarios.iter().map(|one| &one.id);
        ids.map(|id| format!("{}/{id}", self.name))
    }

    /// Who does it, as its file says.
    pub(crate) fn actor(&self) -> &str {
        self.actor.name()
    }

    /// The role that does it; none when anyone, any user or the app does.
    pub(crate) const fn role(&self) -> Option<&String> {
        match &self.actor {
            Actor::Role(name) => Some(name),
            Actor::Anyone | Actor::User | Actor::System => None,
        }
    }

    /// The file's text.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\nactor = {}\n{}{}",
            entity::quote(&self.name),
            entity::quote(&self.about),
            entity::quote(self.actor.name()),
            entity::array("uses", &self.uses),
            entity::array("rules", &self.rules)
        );
        for one in &self.scenarios {
            out.push_str(&format!(
                "\n[[scenario]]\nid = {}\nkind = {}\nstarts = {}\n{}outcome = {}\n",
                entity::quote(&one.id),
                entity::quote(one.kind.name()),
                entity::quote(&one.starts),
                entity::array("steps", &one.steps),
                entity::quote(&one.outcome)
            ));
            if !one.cases.is_empty() {
                out.push_str("cases = [\n");
                for case in &one.cases {
                    out.push_str(&format!(
                        "    {{ field = {}, value = {}, then = {} }},\n",
                        entity::quote(&case.field),
                        entity::quote(&case.value),
                        entity::quote(case.then.name())
                    ));
                }
                out.push_str("]\n");
            }
            if one.clock {
                out.push_str("clock = true\n");
            }
        }
        out
    }
}

impl Record for Rule {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !is_kebab(&self.name, 1) {
            out.push(format!(
                "`{}` is not a rule's name: lower-case words joined by `-`, as `own-tasks`",
                self.name
            ));
        }
        if !says(&self.says) {
            out.push("a rule needs `says`, the rule in one sentence".to_owned());
        }
        let held = self
            .held_by
            .strip_prefix(SCENARIO)
            .and_then(|name| name.split_once('/'))
            .is_some_and(|(capability, id)| is_kebab(capability, 2) && is_kebab(id, 1));
        if !held {
            out.push(format!(
                "`held_by` is `{}`: it names the scenario that shows the rule, as \
                 `{SCENARIO}finish-task/another-users-task`",
                self.held_by
            ));
        }
        out
    }
}

impl Rule {
    /// The file's text.
    fn text(&self) -> String {
        format!(
            "name = {}\nsays = {}\nheld_by = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.says),
            entity::quote(&self.held_by)
        )
    }
}

/// `ignibyte make:product`.
///
/// # Errors
///
/// [`Error::Specs`] when the product is refused, [`Error::Refused`] when the
/// app has one or lacks the package that runs its scenarios, and what [`engine::apply`] returns.
pub(crate) fn product(
    root: &Path,
    given: &ProductArguments<'_>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let has = trace::things(root)?;
    let product = Product {
        promise: given.promise.to_owned(),
        audience: given.audience.to_owned(),
        never: given.never.clone(),
        untold: UNTOLD
            .iter()
            .enumerate()
            .filter(|(nth, (thing, _))| *nth < ALWAYS || has.iter().any(|one| one == thing))
            .map(|(_, (thing, reason))| Untold {
                thing: (*thing).to_owned(),
                reason: (*reason).to_owned(),
            })
            .collect(),
    };
    refuse(product.problems())?;
    shell::packages(root, &catalog::recipe("product")?)?;
    let mut plan = vec![planned("product", "", product.text())?];
    record::absent(root, "make:product", &plan)?;
    plan.extend(scenarios::planned(&[])?);
    engine::apply(root, &plan, mode)
}

/// `ignibyte make:capability`.
///
/// # Errors
///
/// [`Error::Specs`] when the capability is refused, [`Error::Refused`] when
/// the app has it or has no product, and what [`engine::apply`] returns.
pub(crate) fn capability(
    root: &Path,
    given: &CapabilityArguments<'_>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let actor = given.actor.unwrap_or("user");
    let actor = Actor::from(actor.to_owned());
    // A run plans what a role does before it makes the role, which is code.
    // `ignibyte trace` is red until it has.
    let told = match &actor {
        Actor::Role(name) if !role::names(root)?.contains(name) => Some(format!(
            "`{name}` is no role of the app's yet; `ignibyte make:role {name} --about …` makes it, \
             once the plan has passed"
        )),
        _ => None,
    };
    let capability = Capability {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        actor,
        uses: given.uses.clone(),
        rules: given.rules.clone(),
        scenarios: vec![Scenario {
            id: given.scenario.unwrap_or(given.name).to_owned(),
            kind: Shows::Primary,
            starts: given.starts.to_owned(),
            steps: given.steps.clone(),
            outcome: given.outcome.to_owned(),
            cases: Vec::new(),
            clock: false,
        }],
    };
    refuse(capability.problems())?;
    let seam = planned("capability", given.name, capability.text())?;
    known(root, mode)?;
    let mut all = record::load(root, CAPABILITIES, SUFFIX)?;
    all.push((seam.path.clone(), capability));
    all.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut lines = make(
        root,
        "capability",
        given.name,
        seam,
        scenarios::planned(&all)?,
        mode,
    )?;
    if mode == Mode::Write {
        lines.extend(told);
    }
    Ok(lines)
}

/// `ignibyte make:rule`: the rule `name`, which says `says` and is shown by
/// the scenario `held_by`.
///
/// # Errors
///
/// What [`capability`] returns.
pub(crate) fn rule(
    root: &Path,
    name: &str,
    says: &str,
    held_by: &str,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let rule = Rule {
        name: name.to_owned(),
        says: says.to_owned(),
        held_by: held_by.to_owned(),
    };
    refuse(rule.problems())?;
    let seam = planned("rule", name, rule.text())?;
    known(root, mode)?;
    make(root, "rule", name, seam, Vec::new(), mode)
}

/// Refuses to write while what the open run rests on has not come back.
fn known(root: &Path, mode: Mode) -> Result<(), Error> {
    if mode == Mode::Write
        && let Some(reason) = knowledge::waits(root, None)?
    {
        return Err(Error::Refused(reason));
    }
    Ok(())
}

/// Refuses when `problems` has a line.
fn refuse(problems: Vec<String>) -> Result<(), Error> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(problems))
    }
}

/// Writes `seam`, the file the recipe `id` writes for `name`, and what
/// follows from it.
fn make(
    root: &Path,
    id: &str,
    name: &str,
    seam: Planned,
    rest: Vec<Planned>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    if read(root)?.is_none() {
        return Err(missing());
    }
    let mut plan = vec![seam];
    record::absent(root, &format!("make:{id} {name}"), &plan)?;
    plan.extend(rest);
    engine::apply(root, &plan, mode)
}

/// The refusal of an app that has no product model.
fn missing() -> Error {
    Error::Refused(format!(
        "`{FILE}` is missing: the app does not say what it is for; `ignibyte make:product` \
         writes it"
    ))
}

/// The file the recipe `id` writes for `name`.
fn planned(id: &str, name: &str, text: String) -> Result<Planned, Error> {
    let recipe = catalog::recipe(id)?;
    let output = recipe.output("spec")?;
    Ok(Planned {
        path: render::path(&recipe, &output.path, &[("file", name)])?,
        kind: output.kind,
        recipe: recipe.id.clone(),
        text,
        region: None,
        anchor: None,
    })
}

/// What the app says it is for; none when it does not.
///
/// # Errors
///
/// [`Error::Specs`] when the file is refused.
pub(crate) fn read(root: &Path) -> Result<Option<Product>, Error> {
    let Some(text) = engine::read(&root.join(FILE))? else {
        return Ok(None);
    };
    let product: Product = toml::from_str(&text)
        .map_err(|error| Error::Specs(vec![format!("{FILE}: {}", error.message())]))?;
    let problems = product.problems();
    refuse(
        problems
            .into_iter()
            .map(|line| format!("{FILE}: {line}"))
            .collect(),
    )?;
    Ok(Some(product))
}

/// The app's whole model.
///
/// # Errors
///
/// [`Error::Refused`] when the app has none, and [`Error::Specs`] naming
/// each file that is refused.
pub(crate) fn model(root: &Path) -> Result<Model, Error> {
    Ok(Model {
        product: read(root)?.ok_or_else(missing)?,
        capabilities: record::load(root, CAPABILITIES, SUFFIX)?,
        rules: record::load(root, RULES, SUFFIX)?,
    })
}

/// The app's capabilities, each with its file.
///
/// # Errors
///
/// [`Error::Specs`] naming each file that is refused.
pub(crate) fn capabilities(root: &Path) -> Result<Vec<(String, Capability)>, Error> {
    record::load(root, CAPABILITIES, SUFFIX)
}

/// The scenarios that the app at `root` had at the commit `commit`, by
/// `<capability>/<id>`. A capability there that this `ignibyte` does not read has none.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn scenarios_in(root: &Path, commit: &str) -> Result<BTreeSet<String>, Error> {
    let mut out = BTreeSet::new();
    let files = git::files(root, commit, &[CAPABILITIES])?;
    let specs = files.iter().filter(|path| path.ends_with(SUFFIX));
    for path in specs {
        if let Ok(one) = toml::from_str::<Capability>(&git::text(root, commit, path)?) {
            out.extend(one.addresses());
        }
    }
    Ok(out)
}

/// The app's rules, each with its file.
///
/// # Errors
///
/// [`Error::Specs`] naming each file that is refused.
pub(crate) fn rules(root: &Path) -> Result<Vec<(String, Rule)>, Error> {
    record::load(root, RULES, SUFFIX)
}

/// What `regenerate` writes for the app's model: its files, the runner of
/// its scenarios and their specs; nothing in an app that has none.
///
/// # Errors
///
/// [`Error::Specs`] naming each file that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let Some(product) = read(root)? else {
        return Ok(Vec::new());
    };
    let capabilities: Vec<(String, Capability)> = record::load(root, CAPABILITIES, SUFFIX)?;
    let rules: Vec<(String, Rule)> = record::load(root, RULES, SUFFIX)?;
    let mut out = vec![planned("product", "", product.text())?];
    for (_, one) in &capabilities {
        out.push(planned("capability", &one.name, one.text())?);
    }
    for (_, one) in &rules {
        out.push(planned("rule", &one.name, one.text())?);
    }
    out.extend(scenarios::planned(&capabilities)?);
    out.push(helpers::planned(root)?);
    Ok(out)
}

/// The capabilities and the rules as the surface names them.
///
/// # Errors
///
/// What [`current`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    let mut out = Vec::new();
    for (path, one) in record::load::<Capability>(root, CAPABILITIES, SUFFIX)? {
        let item = Item {
            name: one.name,
            about: Some(one.about),
            uses: one.uses,
            path,
            ..Item::default()
        };
        out.push(("capability", item));
    }
    for (path, one) in record::load::<Rule>(root, RULES, SUFFIX)? {
        let item = Item {
            name: one.name,
            about: Some(one.says),
            path,
            ..Item::default()
        };
        out.push(("rule", item));
    }
    Ok(out)
}
