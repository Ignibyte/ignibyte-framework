//! The `service`, `check`, `command`, `job`, `notification` and `middleware`
//! recipes: what an app does away from a page. Laravel Rust finds most of
//! them by an attribute in any declared module, so a recipe writes the
//! file, which is a seam, declares it, and records it in `parts/`. The
//! record is what tells a made file from one written by hand.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog::{self, Kind, Output, Recipe};
use crate::engine::{self, Mode, Planned};
use crate::entity;
use crate::entity::Drops;
use crate::entity::Field;
use crate::entity::Type;
use crate::error::Error;
use crate::inbox;
use crate::library;
use crate::outputs;
use crate::record::{self, Record};
use crate::render;
use crate::rules;
use crate::schedule::{self, When};
use crate::shell;
use crate::surface::{self, Item};
use crate::words::{self, Mail, Notice, Words};
use crate::written;

/// The folder of the specs.
const FOLDER: &str = "parts";

/// The six recipes, which are also the six kinds of part.
const KINDS: [&str; 6] = [
    "service",
    "check",
    "command",
    "job",
    "notification",
    "middleware",
];

/// The outputs of the `job` recipe that only an app with a job on a schedule
/// has.
const SCHEDULED: [&str; 3] = ["when", "runs", "schedule"];

/// The output of the `job` recipe that only an app with a job in a zone has.
const ZONED: &str = "zoned";

/// The migrations of an app with a job on a schedule, in order: the table of the
/// runs, and a second later the job each was queued as.
const RUNS: [&str; 2] = ["migration", QUEUED];

/// The one of [`RUNS`] that an app whose schedule is older lacks.
const QUEUED: &str = "queued-migration";

/// What `to` says of a notification to someone with no account.
const ADDRESS: &str = "address";

/// What a check may be of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    /// A posted text, which its spec leaves out.
    Text,
    /// A date.
    Date,
    /// A time of day.
    Time,
}

impl Subject {
    /// What a check is of whose spec's `of` is `named`; none for no kind of check.
    fn named(named: Option<&str>) -> Option<Self> {
        match named {
            None => Some(Self::Text),
            Some("date") => Some(Self::Date),
            Some("time") => Some(Self::Time),
            Some(_) => None,
        }
    }

    /// What the check of a field of type `ty` is of.
    const fn of(ty: Type) -> Self {
        match ty {
            Type::Date => Self::Date,
            Type::Time => Self::Time,
            _ => Self::Text,
        }
    }

    /// Its word in a spec.
    const fn word(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Date => "date",
            Self::Time => "time",
        }
    }
}

/// The channels a notification may name in `via`.
const CHANNELS: [&str; 2] = ["mail", "app"];

/// Where the app's migrations are.
const MIGRATIONS: &str = "database/migrations";

/// What a Rust file's name ends in.
const RUST: &str = ".rs";

/// The outputs of a notification whose spec declares its words.
const DECLARED: &str = "declared";

/// What a middleware may stand around: the ids of its recipe's two wires.
const PLACES: [&str; 2] = ["web", "all"];

/// A part of the app. `command` is a command's alone and `on` a
/// middleware's.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Part {
    /// The part, in Pascal case.
    name: String,
    /// One line saying what it is for.
    about: String,
    /// The name a command is run by.
    command: Option<String>,
    /// What a middleware stands around.
    on: Option<String>,
    /// When a job is queued by the clock, in words: `daily at 07:00`.
    schedule: Option<String>,
    /// How a notification reaches its user: `mail`, `app` or `mail,app`; mail
    /// when none.
    via: Option<String>,
    /// Whom a notification goes to: `address`, someone with no account; a user
    /// when none.
    to: Option<String>,
    /// What a check is of: `date`, `time`, or a text when none.
    of: Option<String>,
    /// A notification's mail's subject; its name as a sentence when none.
    subject: Option<String>,
    /// What code gives a notification whose words its spec declares, by
    /// name: `text`, `number` or `lines`, the first two optional with `?`.
    /// A notification with none is the app's to write.
    fields: Option<BTreeMap<String, String>>,
    /// The lines of its mail.
    mail: Option<Mail>,
    /// The notice it keeps.
    notice: Option<Notice>,
}

/// A check of the app's, as a field names it.
#[derive(Debug, Clone)]
pub(crate) struct Check {
    /// Its name: `CheckDigit`.
    pub(crate) name: String,
    /// What it is of.
    pub(crate) of: Subject,
}

/// What `ignibyte make:<kind>` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The part, in Pascal case.
    pub(crate) name: &'given str,
    /// What it is for.
    pub(crate) about: &'given str,
    /// The name a command is run by.
    pub(crate) command: Option<&'given str>,
    /// What a middleware stands around; the web routes when none is given.
    pub(crate) on: Option<&'given str>,
    /// When a job is queued by the clock.
    pub(crate) schedule: Option<&'given str>,
    /// How a notification reaches its user.
    pub(crate) via: Option<&'given str>,
    /// Whom a notification goes to: `address`, or a user when none.
    pub(crate) to: Option<&'given str>,
    /// What a check is of: `text`, `date` or `time`.
    pub(crate) of: Option<&'given str>,
    /// A notification's mail's subject.
    pub(crate) subject: Option<&'given str>,
    /// A notification's fields, each `<name>:<type>`, whose words its spec
    /// then declares.
    pub(crate) fields: Vec<String>,
    /// The version of the migration the first job on a schedule, or the first
    /// notification kept in the app, writes.
    pub(crate) at: Option<&'given str>,
}

/// What the templates of one part are given.
#[derive(Debug, Serialize)]
struct View<'part> {
    /// The name: `TaskDigest`.
    name: &'part str,
    /// The name in snake case: `task_digest`.
    file: String,
    /// The name in kebab case: `task-digest`.
    kebab: String,
    /// The name as a line of text: `Task digest`.
    subject: String,
    /// What it is for.
    about: &'part str,
    /// The name a command is run by.
    command: &'part str,
    /// A job's schedule in words, or nothing.
    schedule: &'part str,
    /// Minutes between two moments the schedule is due; 0 for one in a zone.
    period: u32,
    /// Minutes after the epoch of a moment it is due.
    offset: u32,
    /// Laravel's cron line for it; empty for one in a zone.
    cron: String,
    /// The zone the schedule is in; empty for one in UTC.
    zone: String,
    /// The hour it is due there.
    hour: u32,
    /// The minute.
    minute: u32,
    /// The day of the week it is due there, as `Monday`; empty for each day.
    day: &'static str,
    /// Whether a notification is mailed.
    mail: bool,
    /// Whether a notification is kept in the app.
    app: bool,
    /// Whether a notification goes to an address, not to a user.
    address: bool,
    /// What a check is of: `date`, `time` or `text`.
    of: &'part str,
    /// A notification's words, when its spec declares them.
    words: Option<Words>,
}

/// What the template that declares every part of a kind is given.
#[derive(Debug, Serialize)]
struct Listing<'part> {
    /// The parts, in their files' order.
    parts: Vec<View<'part>>,
    /// The jobs on a schedule among them.
    scheduled: Vec<View<'part>>,
    /// Whether a notification goes to an address.
    addressed: bool,
}

impl Record for Part {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("part", &self.name, &self.about);
        if rules::is_keyword(&rules::snake(&self.name)) {
            out.push(format!("`{}` names a file Rust keeps", self.name));
        }
        out
    }
}

impl Part {
    /// What this part, as one of `kind`, is refused for.
    fn misplaced(&self, kind: &str) -> Vec<String> {
        let mut out = Vec::new();
        match (&self.command, kind) {
            (Some(name), "command") if is_command(name) => {}
            (Some(name), "command") => out.push(format!(
                "`{name}` is not a command's name: words of a-z, 0-9 and `-`, parted by `:`, as \
                 `reports:send`"
            )),
            (None, "command") => out.push(
                "a command needs the name it is run by, as `--command reports:send`".to_owned(),
            ),
            (Some(_), _) => out.push(format!("a {kind} has no `command`")),
            (None, _) => {}
        }
        match (self.on.as_deref(), kind) {
            (Some(on), "middleware") if PLACES.contains(&on) => {}
            (_, "middleware") => {
                out.push("`on` is what a middleware stands around: `web` or `all`".to_owned());
            }
            (Some(_), _) => out.push(format!("a {kind} has no `on`")),
            (None, _) => {}
        }
        match (self.schedule.as_deref(), kind) {
            (Some(words), "job") => out.extend(schedule::read(words).err()),
            (Some(_), _) => out.push(format!("a {kind} has no `schedule`; a job has")),
            (None, _) => {}
        }
        match (self.via.as_deref(), kind) {
            (Some(via), "notification") => {
                let named: Vec<&str> = via.split(',').map(str::trim).collect();
                let mut sorted = named.clone();
                sorted.sort_unstable();
                sorted.dedup();
                if named.is_empty()
                    || sorted.len() != named.len()
                    || named.iter().any(|one| !CHANNELS.contains(one))
                {
                    out.push(format!(
                        "`via = \"{via}\"` names no channels; they are `mail`, `app` or `mail,app`"
                    ));
                }
            }
            (Some(_), _) => out.push(format!("a {kind} has no `via`; a notification has")),
            (None, _) => {}
        }
        match (self.of.as_deref(), kind) {
            (None, _) => {}
            (named, "check") if Subject::named(named).is_some() => {}
            (Some(of), "check") => out.push(format!(
                "`of = \"{of}\"` is no kind of check: `date`, `time`, or a text when it says none"
            )),
            (Some(_), _) => out.push(format!("a {kind} has no `of`; a check has")),
        }
        if kind == "notification" {
            out.extend(words::problems(
                self.subject.as_deref(),
                self.fields.as_ref(),
                self.mail.as_ref(),
                self.notice.as_ref(),
                (self.goes("mail"), self.goes("app")),
            ));
        } else if self.subject.is_some()
            || self.fields.is_some()
            || self.mail.is_some()
            || self.notice.is_some()
        {
            out.push(format!(
                "a {kind} has no `subject`, `[fields]`, `[mail]` or `[notice]`; a notification has"
            ));
        }
        match self.to.as_deref() {
            Some(_) if kind != "notification" => {
                out.push(format!("a {kind} has no `to`; a notification has"));
            }
            Some(ADDRESS) if self.goes("app") => out.push(
                "`to = \"address\"` is someone with no account, whose notice no inbox keeps; \
                 `via` is `mail`"
                    .to_owned(),
            ),
            Some(ADDRESS) | None => {}
            Some(to) => out.push(format!(
                "`to = \"{to}\"` is no one a notification goes to: `address`, or a user when \
                 it says none"
            )),
        }
        out
    }

    /// Whether this notification goes by `channel`; by mail when it names none.
    fn goes(&self, channel: &str) -> bool {
        self.via.as_deref().map_or(channel == "mail", |via| {
            via.split(',').any(|one| one.trim() == channel)
        })
    }

    /// The spec's text.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.about)
        );
        let keys = [
            ("command", &self.command),
            ("on", &self.on),
            ("schedule", &self.schedule),
            ("via", &self.via),
            ("to", &self.to),
            ("of", &self.of),
        ];
        for (key, value) in keys {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {}\n", entity::quote(value)));
            }
        }
        out.push_str(&words::text(
            self.subject.as_deref(),
            self.fields.as_ref(),
            self.mail.as_ref(),
            self.notice.as_ref(),
        ));
        out
    }

    /// Whether this job's schedule is in a zone.
    fn is_zoned(&self) -> bool {
        let words = self.schedule.as_deref();
        words.is_some_and(|words| matches!(schedule::read(words), Ok(When::Zoned { .. })))
    }

    /// Whether its spec declares its words, which are then generated.
    fn is_declared(&self) -> bool {
        self.fields.is_some()
    }

    /// What the templates are given.
    fn view(&self) -> View<'_> {
        let file = rules::snake(&self.name);
        let words = self.schedule.as_deref().unwrap_or_default();
        let (mut period, mut offset, mut cron) = (0, 0, String::new());
        let (mut zone, mut hour, mut minute, mut day) = (String::new(), 0, 0, "");
        match schedule::read(words) {
            Ok(When::Every {
                period: every,
                offset: from,
                cron: line,
            }) => (period, offset, cron) = (every, from, line),
            Ok(When::Zoned {
                zone: name,
                hour: at,
                minute: past,
                day: on,
            }) => (zone, hour, minute, day) = (name, at, past, on.unwrap_or_default()),
            Err(_) => {}
        }
        let subject = self
            .subject
            .clone()
            .unwrap_or_else(|| rules::sentence(&file));
        View {
            words: self.fields.as_ref().map(|fields| {
                words::words(&subject, fields, self.mail.as_ref(), self.notice.as_ref())
            }),
            schedule: words,
            period,
            offset,
            cron,
            zone,
            hour,
            minute,
            day,
            mail: self.goes("mail"),
            app: self.goes("app"),
            address: self.to.as_deref() == Some(ADDRESS),
            of: self.of.as_deref().unwrap_or("text"),
            name: &self.name,
            kebab: file.replace('_', "-"),
            subject,
            file,
            about: &self.about,
            command: self.command.as_deref().unwrap_or_default(),
        }
    }
}

/// Whether `name` is one a command may be run by.
fn is_command(name: &str) -> bool {
    name.split(':').all(|word| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

/// `ignibyte make:<kind>`: the part `given` describes.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused, [`Error::Refused`] when the app has
/// its command or one of its files, and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    kind: &str,
    given: &Arguments<'_>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let place = (kind == "middleware").then(|| given.on.unwrap_or("web").to_owned());
    let part = Part {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        command: given.command.map(str::to_owned),
        on: place,
        schedule: given.schedule.map(str::to_owned),
        via: given.via.map(str::to_owned),
        to: given.to.map(str::to_owned),
        // A check of a text says none: its spec is as it was.
        of: given.of.filter(|of| *of != "text").map(str::to_owned),
        subject: given.subject.map(str::to_owned),
        fields: None,
        mail: None,
        notice: None,
    };
    let part = if given.fields.is_empty() {
        part
    } else {
        let channels = (part.goes("mail"), part.goes("app"));
        let declared =
            words::made(&given.fields, channels).map_err(|problem| Error::Specs(vec![problem]))?;
        let subject = part
            .subject
            .clone()
            .unwrap_or_else(|| rules::sentence(&rules::snake(&part.name)));
        Part {
            subject: Some(subject),
            fields: Some(declared.fields),
            mail: declared.mail,
            notice: declared.notice,
            ..part
        }
    };
    if kind == "check" && part.of.as_deref() == Some(Subject::Time.word()) && !shell::present(root)?
    {
        return Err(Error::Refused(
            "the app has no shell, whose pages read a time for its check; run `ignibyte \
             make:shell` first"
                .to_owned(),
        ));
    }
    let recipe = catalog::recipe(kind)?;
    let mut problems = part.problems();
    problems.extend(part.misplaced(kind));
    problems.extend(taken(root, &recipe, &part)?);
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let mut all = parts(root, kind)?;
    if let Some(command) = &part.command
        && (surface::known(root)?.contains(command)
            || all.iter().any(|(_, other)| other.command == part.command))
    {
        return Err(Error::Refused(format!(
            "the app has a command `{command}`; choose another name"
        )));
    }
    let file = rules::snake(&part.name);
    let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
    let new = [(path, part)];
    record::absent(
        root,
        &format!("make:{kind} {}", given.name),
        &plan(&recipe, &new)?,
    )?;
    let kept = all.iter().any(|(_, part)| part.goes("app"));
    let keeps = new.iter().any(|(_, part)| part.goes("app"));
    all.extend(new);
    all.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut plan = plan(&recipe, &all)?;
    if keeps {
        plan.extend(inbox::plan(root, &recipe, &library::shelf(root)?)?);
    }
    let first: &[&str] = match kind {
        // What `runs.rs` reads: an app whose schedule is older lacks the second.
        "job" if all.iter().any(|(_, part)| part.schedule.is_some()) => &RUNS,
        // The column of a notice's body comes a second after the inbox's table.
        "notification" if keeps && !kept => &["inbox-migration", "inbox-body-migration"],
        _ => &[],
    };
    plan.extend(unmigrated(root, &recipe, first, given.at)?);
    if kind == "job" {
        unowned(root, &recipe, &plan)?;
    }
    let mut out = engine::apply(root, &plan, mode)?;
    // The inbox's link is the nav's, which the pages write.
    if keeps && !kept && mode == Mode::Write {
        out.extend(entity::regenerate(root, Drops::Refused, None, mode)?);
    }
    Ok(out)
}

/// The migrations `ids` of `recipe` that the app has not, in order: the first at the
/// version `at`, or the app's next, and each a second after the one before. An app
/// whose last schedule or inbox went has its table still, and the migration of it.
///
/// # Errors
///
/// [`Error::Refused`] when `at` is no later version, and [`Error::Io`] when the
/// app's migrations cannot be listed.
fn unmigrated(
    root: &Path,
    recipe: &Recipe,
    ids: &[&str],
    at: Option<&str>,
) -> Result<Vec<Planned>, Error> {
    let stems = engine::stems(&root.join(MIGRATIONS), RUST)?;
    let mut out = Vec::new();
    let mut last: Option<String> = None;
    for id in ids {
        if is_there(&stems, recipe, id)? {
            continue;
        }
        let version = match &last {
            Some(last) => rules::next_version(last),
            None => entity::version(root, at)?,
        };
        out.push(migration(recipe, id, &version)?);
        last = Some(version);
    }
    Ok(out)
}

/// Whether one of `stems`, the app's migrations, is the migration `id` of `recipe`,
/// at whatever version.
fn is_there(stems: &[String], recipe: &Recipe, id: &str) -> Result<bool, Error> {
    let unversioned = migration(recipe, id, "")?.path;
    let name = unversioned
        .strip_prefix(MIGRATIONS)
        .and_then(|rest| rest.trim_start_matches('/').strip_suffix(RUST))
        .unwrap_or(&unversioned);
    Ok(stems.iter().any(|stem| stem.ends_with(name)))
}

/// The migration `id` of `recipe`, at `version`.
fn migration(recipe: &Recipe, id: &str, version: &str) -> Result<Planned, Error> {
    let output = recipe.output(id)?;
    Ok(Planned {
        path: render::path(recipe, &output.path, &[("version", version)])?,
        ..outputs::planned(recipe, output)?
    })
}

/// Whether the app at `root` lacks the migration `id` of `recipe`.
///
/// # Errors
///
/// [`Error::Io`] when its migrations cannot be listed.
pub(crate) fn lacks(root: &Path, recipe: &Recipe, id: &str) -> Result<bool, Error> {
    let stems = engine::stems(&root.join(MIGRATIONS), RUST)?;
    Ok(!is_there(&stems, recipe, id)?)
}

/// The migration `id` of `recipe`, which an older app is given: its version is `at`,
/// or a second after `newest`, which it then is.
///
/// # Errors
///
/// [`Error::Refused`] when `at` is no later version.
pub(crate) fn later(
    root: &Path,
    recipe: &Recipe,
    id: &str,
    at: Option<&str>,
    newest: &mut Option<String>,
) -> Result<Planned, Error> {
    let version = if newest.is_some() {
        rules::version(at, newest.as_deref()).map_err(Error::Refused)?
    } else {
        entity::version(root, at)?
    };
    let planned = migration(recipe, id, &version)?;
    *newest = Some(version);
    Ok(planned)
}

/// Whether the app at `root` has a job on a schedule and lacks the migration of
/// `job_runs.queued_id`.
fn is_unqueued(root: &Path, recipe: &Recipe) -> Result<bool, Error> {
    let is_scheduled = parts(root, "job")?
        .iter()
        .any(|(_, part)| part.schedule.is_some());
    Ok(is_scheduled && lacks(root, recipe, QUEUED)?)
}

/// The migration of `job_runs.queued_id`, when the app has a job on a schedule and
/// lacks it, as [`later`] gives it.
///
/// # Errors
///
/// What [`later`] returns, and [`Error::Specs`] naming each spec that is refused.
pub(crate) fn queued(
    root: &Path,
    at: Option<&str>,
    newest: &mut Option<String>,
) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("job")?;
    if !is_unqueued(root, &recipe)? {
        return Ok(Vec::new());
    }
    Ok(vec![later(root, &recipe, QUEUED, at, newest)?])
}

/// What `regenerate --check` says of the migration a schedule lacks.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn missing(root: &Path) -> Result<Vec<String>, Error> {
    Ok(is_unqueued(root, &catalog::recipe("job")?)?
        .then(|| "missing the migration of `job_runs.queued_id` (recipe `job`)".to_owned())
        .into_iter()
        .collect())
}

/// What `regenerate` writes for the app's parts.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    for kind in KINDS {
        let all = parts(root, kind)?;
        let recipe = catalog::recipe(kind)?;
        let mut planned = plan(&recipe, &all)?;
        if kind == "notification" && all.iter().any(|(_, part)| part.goes("app")) {
            planned.extend(inbox::plan(root, &recipe, &library::shelf(root)?)?);
        }
        if kind == "notification" {
            handed(root, &planned)?;
        }
        if kind == "job" {
            unowned(root, &recipe, &planned)?;
        }
        // With the last part of a kind gone, what declared them is rewritten
        // empty, and an app that never had one is left alone.
        let mut had = !all.is_empty();
        for one in &planned {
            had = had || engine::holds(root, one)?;
        }
        if had {
            out.extend(planned);
        }
        moved(root, &recipe, &all)?;
    }
    Ok(out)
}

/// Refuses a job whose file is one that a schedule needs, as `Runs`, whose
/// `src/jobs/runs.rs` the first job on a schedule would write over.
fn displaced(recipe: &Recipe, parts: &[(String, Part)]) -> Result<(), Error> {
    let mut problems = Vec::new();
    for id in SCHEDULED {
        let needed = &recipe.output(id)?.path;
        for (path, part) in parts {
            let file = rules::snake(&part.name);
            if render::path(recipe, &recipe.output("file")?.path, &[("file", &file)])? == *needed {
                problems.push(format!(
                    "{path}: a job on a schedule needs `{needed}`, which is the job `{}`'s; give \
                     that job another name",
                    part.name
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(problems))
    }
}

/// Refuses to write what a schedule needs over a file that is the app's.
fn unowned(root: &Path, recipe: &Recipe, planned: &[Planned]) -> Result<(), Error> {
    let mut problems = Vec::new();
    for id in SCHEDULED.into_iter().chain([ZONED]) {
        let path = &recipe.output(id)?.path;
        let is_written = planned
            .iter()
            .any(|one| one.kind == Kind::Generated && one.path == *path);
        // A job's own seam may be there, as `Runs`'s is, while no job has a schedule.
        if !is_written {
            continue;
        }
        let text = engine::read(&root.join(path))?;
        if text.is_some_and(|text| !written::is_generated(&text)) {
            problems.push(format!(
                "`{path}` is the app's, with no `@generated` line, and a job on a schedule needs \
                 that file: move what it holds elsewhere, then delete it"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(problems))
    }
}

/// Refuses to write a notification's declared words over a file that is the
/// app's, written by hand: what it does is to be moved into the spec first.
fn handed(root: &Path, planned: &[Planned]) -> Result<(), Error> {
    let mut problems = Vec::new();
    for one in planned.iter().filter(|one| one.kind == Kind::Generated) {
        let Some(text) = engine::read(&root.join(&one.path))? else {
            continue;
        };
        if !written::is_generated(&text) {
            problems.push(format!(
                "`{}` is the app's, with no `@generated` line, and its spec now declares its \
                 words: move what it says into the spec, then delete the file",
                one.path
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(problems))
    }
}

/// The file `output` writes for each of `parts`. A notification kept in the
/// app alone has no mail's view, and one whose spec declares its words has
/// them generated, in place of its seams.
fn each(recipe: &Recipe, output: &Output, parts: &[(String, Part)]) -> Result<Vec<Planned>, Error> {
    let declared = output.id.starts_with(DECLARED);
    let mailed = parts.iter().filter(|(_, part)| {
        part.is_declared() == declared && (!output.id.ends_with("view") || part.goes("mail"))
    });
    let mut out = Vec::new();
    for (_, part) in mailed {
        let view = part.view();
        let names = [("file", view.file.as_str()), ("kebab", view.kebab.as_str())];
        out.push(outputs::rendered(recipe, output, &names, &view)?);
    }
    Ok(out)
}

/// Refuses while a file still holds the line of a place a middleware is no
/// longer in. The line is in the app's file, so the app takes it out.
fn moved(root: &Path, recipe: &Recipe, parts: &[(String, Part)]) -> Result<(), Error> {
    let mut problems = Vec::new();
    for output in &recipe.outputs {
        for (path, part) in parts {
            let on = part.on.as_deref();
            if !PLACES.contains(&output.id.as_str()) || on == Some(output.id.as_str()) {
                continue;
            }
            let wire = stood(recipe, output, part)?;
            let line = wire.text.trim();
            let text = engine::read(&root.join(&wire.path))?.unwrap_or_default();
            if text.lines().any(|held| held.trim() == line) {
                problems.push(format!(
                    "{path}: `on` is `{}`, and `{}` still has the line for `{}`; take out `{line}`",
                    on.unwrap_or_default(),
                    wire.path,
                    output.id
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(problems))
    }
}

/// What `part` is refused for because its name is taken: a type its own
/// file uses, or a name in the app's file that will declare it.
fn taken(root: &Path, recipe: &Recipe, part: &Part) -> Result<Vec<String>, Error> {
    let name = part.name.as_str();
    let mut out = Vec::new();
    if rules::is_prelude(name) || recipe.names().any(|import| import == name) {
        out.push(format!("`{name}` is a type its own file uses"));
    }
    let file = rules::snake(name);
    for output in recipe.outputs.iter().filter(|one| one.kind == Kind::Region) {
        let text = engine::read(&root.join(&output.path))?.unwrap_or_default();
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        let mut words =
            code.flat_map(|line| line.split(|c: char| !c.is_alphanumeric() && c != '_'));
        // A part made before is named by its own file.
        let made = root.join(output.path.replace("mod.rs", &format!("{file}.rs")));
        if words.any(|word| word == file) && !made.is_file() {
            out.push(format!("`{}` has a `{file}` already", output.path));
        }
    }
    Ok(out)
}

/// Every part of the app as the surface names it, by kind, with the name a
/// command is run by.
///
/// # Errors
///
/// What [`current`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    let mut out = Vec::new();
    for kind in KINDS {
        let recipe = catalog::recipe(kind)?;
        for (_, part) in parts(root, kind)? {
            let file = rules::snake(&part.name);
            out.push((
                kind,
                Item {
                    path: render::path(&recipe, &recipe.output("file")?.path, &[("file", &file)])?,
                    name: part.command.unwrap_or(part.name),
                    about: Some(part.about),
                    schedule: part.schedule,
                    ..Item::default()
                },
            ));
        }
    }
    Ok(out)
}

/// Every part of `kind` in the app, with its spec's path, in path order.
fn parts(root: &Path, kind: &str) -> Result<Vec<(String, Part)>, Error> {
    let all: Vec<(String, Part)> = record::load(root, FOLDER, &format!(".{kind}.toml"))?;
    let problems: Vec<String> = all
        .iter()
        .flat_map(|(path, part)| {
            part.misplaced(kind)
                .into_iter()
                .map(move |line| format!("{path}: {line}"))
        })
        .collect();
    if problems.is_empty() {
        Ok(all)
    } else {
        Err(Error::Specs(problems))
    }
}

/// Everything `recipe` writes for `parts`: each part's spec, seams and
/// place in the app, and what declares them all.
fn plan(recipe: &Recipe, parts: &[(String, Part)]) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    let is_scheduled = parts.iter().any(|(_, part)| part.schedule.is_some());
    let is_zoned = parts.iter().any(|(_, part)| part.is_zoned());
    if is_scheduled {
        displaced(recipe, parts)?;
    }
    for output in &recipe.outputs {
        let is_inbox = output.id.starts_with(inbox::OUTPUTS);
        let is_left_out = (!is_scheduled && SCHEDULED.contains(&output.id.as_str()))
            || (!is_zoned && output.id == ZONED);
        if is_inbox || is_left_out {
            continue;
        }
        match output.kind {
            Kind::Seam if output.template.is_none() => {
                out.extend(parts.iter().map(|(path, part)| Planned {
                    path: path.clone(),
                    kind: output.kind,
                    recipe: recipe.id.clone(),
                    text: part.text(),
                    region: None,
                    anchor: None,
                }));
            }
            Kind::Seam => out.extend(each(recipe, output, parts)?),
            Kind::Generated if output.id.starts_with(DECLARED) => {
                out.extend(each(recipe, output, parts)?);
            }
            Kind::Wire if PLACES.contains(&output.id.as_str()) => {
                for (_, part) in parts {
                    if part.on.as_deref() == Some(output.id.as_str()) {
                        out.push(stood(recipe, output, part)?);
                    }
                }
            }
            Kind::Wire => out.push(outputs::planned(recipe, output)?),
            // The migration is written once, by `make`, with its version.
            Kind::Once => {}
            Kind::Generated | Kind::Region => {
                let scheduled = parts
                    .iter()
                    .filter(|(_, part)| part.schedule.is_some())
                    .map(|(_, part)| part.view())
                    .collect();
                let parts: Vec<View<'_>> = parts.iter().map(|(_, part)| part.view()).collect();
                let addressed = parts.iter().any(|part| part.address);
                let listing = Listing {
                    parts,
                    scheduled,
                    addressed,
                };
                let mut planned = outputs::rendered(recipe, output, &[], &listing)?;
                planned.region.clone_from(&output.region);
                out.push(planned);
            }
        }
    }
    Ok(out)
}

/// The line of the app that stands the middleware `part` where `output`
/// says.
fn stood(recipe: &Recipe, output: &Output, part: &Part) -> Result<Planned, Error> {
    let file = rules::snake(&part.name);
    let planned = outputs::planned(recipe, output)?;
    Ok(Planned {
        text: render::path(recipe, &planned.text, &[("file", &file)])?,
        ..planned
    })
}

/// Whether a notification of the app is kept in the app, so that it has an
/// inbox.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn kept(root: &Path) -> Result<bool, Error> {
    Ok(parts(root, "notification")?
        .iter()
        .any(|(_, part)| part.goes("app")))
}

/// The names of the app's checks, which a field's spec may name.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn checks(root: &Path) -> Result<Vec<Check>, Error> {
    let all = parts(root, "check")?;
    Ok(all
        .into_iter()
        .map(|(_, part)| Check {
            of: Subject::named(part.of.as_deref()).unwrap_or(Subject::Text),
            name: part.name,
        })
        .collect())
}

/// A line for each of `fields` that names a check that is none of the app's
/// `checks`, or one of another kind than the field: a date's check is of a
/// date, a time's of a time, and a text's of a text.
pub(crate) fn unchecked(fields: &[(String, Field)], checks: &[Check]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, field) in fields {
        let Some(check) = field.check.as_ref() else {
            continue;
        };
        let needed = Subject::of(field.ty);
        match checks.iter().find(|known| known.name == *check) {
            None => out.push(format!(
                "field `{name}` names the check `{check}`, and the app has none of that name; \
                 `ignibyte make:check {check} --about …{}` makes it",
                match needed {
                    Subject::Text => String::new(),
                    other => format!(" --of {}", other.word()),
                }
            )),
            Some(known) if known.of != needed => out.push(format!(
                "field `{name}` is a {}, and names the check `{check}`, which is of a {}",
                field.ty.name(),
                known.of.word()
            )),
            Some(_) => {}
        }
    }
    out
}
