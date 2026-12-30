//! Whether a target is a copy of ours, and what may be done to it then.
//!
//! [`judge`] compares what a copy's record says with what docker and the instance say, and
//! touches neither. An act takes the [`Owned`] it gives and uses it up, so that the next
//! act needs a new answer.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;

use crate::digest;

/// The image each instance is of, by its id on this machine.
pub const IMAGE: &str = "sha256:64c8b0d31e4ab6ea665e8426ea406a94bf52de3c05b3a4a8bf713704eefa9328";

/// The user the instance is, and who runs the tool.
pub const USER: &str = "1000:1000";

/// The memory an instance may have, with no swap, in bytes.
pub const MEMORY: u64 = 512 << 20;

/// The processors an instance may use, in billionths of one.
pub const PROCESSORS: u64 = 2_000_000_000;

/// The most processes an instance may have.
pub const PROCESSES: u64 = 128;

/// The options of the memory an instance keeps its data in.
pub const DATA: &str = "rw,nosuid,nodev,noexec,size=256m,uid=1000,gid=1000,mode=0700";

/// The options of the memory an instance has for its passing files.
pub const PASSING: &str = "rw,nosuid,nodev,noexec,size=16m,uid=1000,gid=1000,mode=0700";

/// How many hex digits a set's id has.
const SET: usize = 8;

/// The most letters a copy's name has.
const NAME: usize = 8;

/// How far the making of a copy came. Each is recorded once it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Its record is written, and docker was asked nothing yet.
    Intended,
    /// Docker made its container.
    Created,
    /// Its instance runs and answers.
    Started,
    /// Its role and its database are there, and the database says whose it is.
    Named,
    /// The app's migrations ran.
    Migrated,
    /// The fixture's users are there.
    Users,
    /// The fixture's seeds ran.
    Seeded,
    /// It may be used.
    Ready,
}

/// What a copy starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    /// The migrations, the users and the seeds.
    Seeded,
    /// The migrations and the users.
    Users,
    /// The migrations alone.
    Migrated,
}

/// A copy's clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clock {
    /// It stands at a moment.
    Stopped(String),
    /// It runs, so many milliseconds behind the host's.
    Behind(i64),
}

/// A process the tool started for a copy, by what the system says of it: never its
/// command line, and never its environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    /// Its id.
    pub pid: u32,
    /// When it started, in the system's own count.
    pub start: String,
    /// The program it runs.
    pub program: String,
    /// The folder it runs in.
    pub folder: String,
    /// The copy's log it holds, or the process that started it.
    pub log: String,
}

/// What is recorded of a copy, before each act and after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Its set.
    pub set: String,
    /// Its name.
    pub copy: String,
    /// What it starts from.
    pub start: Start,
    /// Its clock.
    pub clock: Clock,
    /// How far its making came.
    pub stage: Stage,
    /// Its label, fresh and random.
    pub label: String,
    /// When its making was intended: before anything of it was there.
    pub intended: String,
    /// Its image.
    pub image: String,
    /// The memory it was given.
    pub memory: u64,
    /// Its database, which is also its role.
    pub database: String,
    /// What its database says of itself.
    pub comment: String,
    /// Its container's whole id, once docker gave it.
    pub id: Option<String>,
    /// When docker made its container, as docker says it.
    pub made: Option<String>,
    /// When its container started, as docker says it.
    pub started: Option<String>,
    /// Which instance it is, and when that began.
    pub instance: Option<Instance>,
    /// Its processes that may still be there, and may be signaled.
    pub processes: Vec<Process>,
    /// What those started that may not be: each must be gone before the copy is.
    pub watched: Vec<Process>,
}

/// An instance, as PostgreSQL tells one from another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    /// The cluster's system identifier.
    pub system: String,
    /// When its server started.
    pub began: String,
}

/// Where a copy must be, from its set's folder and its name alone.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Place {
    /// The set's id.
    pub set: String,
    /// The copy's name.
    pub copy: String,
    /// The copy's folder.
    pub folder: String,
}

/// A mount of a container.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Mount {
    /// Its kind.
    #[serde(rename = "Type")]
    pub kind: String,
    /// What is mounted.
    pub source: String,
    /// Where.
    pub destination: String,
    /// Whether it may be written.
    #[serde(rename = "RW")]
    pub is_written: bool,
}

/// How a container's log is kept.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Log {
    /// The driver.
    #[serde(rename = "Type")]
    pub kind: String,
    /// Its options.
    pub config: BTreeMap<String, String>,
}

/// What docker says of one container, by named fields alone.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Container {
    /// Its whole id.
    pub id: String,
    /// Its image.
    pub image: String,
    /// When docker made it.
    pub created: String,
    /// Its state.
    pub status: String,
    /// When it started.
    pub started: String,
    /// Its label of ours, or nothing.
    pub label: Option<String>,
    /// Its user.
    pub user: String,
    /// Its network.
    pub network: String,
    /// The ports it was to publish.
    pub ports: Option<BTreeMap<String, serde_json::Value>>,
    /// Whether docker starts it again.
    pub restart: String,
    /// Whether its root cannot be written.
    pub read_only: bool,
    /// The capabilities taken from it.
    pub cap_drop: Option<Vec<String>>,
    /// Its security options.
    pub security: Option<Vec<String>>,
    /// Its memory, in bytes.
    pub memory: u64,
    /// Its memory and swap, in bytes.
    pub swap: u64,
    /// Its processors, in billionths.
    pub processors: u64,
    /// The most processes it may have.
    pub processes: Option<u64>,
    /// Its folders in memory.
    pub tmpfs: Option<BTreeMap<String, String>>,
    /// Whether it has the host's rights.
    pub privileged: bool,
    /// Whether it goes when it ends.
    pub auto_remove: bool,
    /// How its log is kept.
    pub log: Log,
    /// Its mounts.
    pub mounts: Vec<Mount>,
}

/// What docker answers when it is asked for one id.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Docker {
    /// Nothing, or nothing that can be read.
    Silent,
    /// That it has no such container.
    Unknown,
    /// The container.
    Found(Box<Container>),
}

/// What docker answers when it is asked for a fresh label.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Labeled {
    /// It was not asked, since the record has an id docker knows.
    Unasked,
    /// Nothing, or nothing that can be read.
    Silent,
    /// No container has it.
    Nowhere,
    /// One has it.
    One(Box<Container>),
    /// More than one has it, by their ids: no fact of any is asked then.
    Many(Vec<String>),
}

/// A database beside PostgreSQL's own.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Database {
    /// Its name.
    pub name: String,
    /// Its owner.
    pub owner: String,
    /// What it says of itself.
    pub comment: Option<String>,
}

/// What a running instance says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Live {
    /// Which it is, asked over the copy's socket.
    pub outside: Instance,
    /// Which it is, asked in the container docker names.
    pub inside: Instance,
    /// Its databases beside PostgreSQL's own.
    pub databases: Vec<Database>,
    /// How many tables its app has.
    pub tables: u32,
    /// How many users its app has.
    pub users: u32,
    /// Whether the role is let into its database with the copy's password.
    pub is_let_in: bool,
    /// How many are connected without the copy's label.
    pub others: u32,
    /// How many are connected with it, as the app's own processes are.
    pub labeled: u32,
}

/// What the private record beside the sets says of a copy, since it was last begun.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Journal {
    /// Its label.
    pub label: String,
    /// Its container's whole id, once docker gave it.
    pub id: Option<String>,
    /// How far its making came.
    pub stage: Stage,
}

/// What was seen of a copy just now.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Seen {
    /// The id docker wrote into the copy's folder.
    pub cid: Option<String>,
    /// What docker says of the recorded id.
    pub docker: Docker,
    /// What docker says of the recorded label.
    pub labeled: Labeled,
    /// What the instance says, when it answers.
    pub live: Option<Live>,
    /// What the private record says of it, or none when it says nothing.
    pub journal: Option<Journal>,
    /// How many recorded processes run.
    pub running: u32,
    /// How many of them may not be signaled.
    pub watched: u32,
    /// How many of its logs are held by a process that is in no record.
    pub strangers: u32,
}

/// What is asked to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    /// The next step of making it, from the stage it has.
    Make,
    /// Any act on a copy that is ready, a reset too.
    Write,
    /// The end of a process of its own, whatever became of its instance.
    Signal,
    /// Its removal.
    Remove,
    /// The removal of one whose instance ended, and its data with it.
    RemoveStopped,
}

/// The first fact that does not hold, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault(String);

/// A target every fact holds of, for one act.
#[derive(Debug, PartialEq, Eq)]
pub struct Owned {
    /// Its container.
    id: String,
    /// Whether that runs.
    is_running: bool,
}

/// What may be done.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The act.
    Owned(Owned),
    /// The container docker made, which the record is to be given first.
    Adopt {
        /// Its whole id.
        id: String,
        /// When docker made it.
        made: String,
    },
    /// Docker made no container: there is a folder alone.
    Bare,
    /// The container is not there any more, and nothing of ours removed it.
    Absent,
}

impl Fault {
    /// The fault of `fact`.
    fn of(fact: &str) -> Self {
        Self(fact.to_owned())
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fault {}

impl Owned {
    /// The container's whole id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The container's whole id, for the one act this is good for.
    #[must_use]
    pub fn into_id(self) -> String {
        self.id
    }

    /// Whether the container runs.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.is_running
    }
}

impl Place {
    /// The one name its database and its role may have.
    #[must_use]
    pub fn database(&self) -> String {
        format!("parity_{}_{}", self.set, self.copy)
    }

    /// What its database must say of itself.
    #[must_use]
    pub fn comment(&self) -> String {
        format!("ignibyte-parity {} {}", self.set, self.copy)
    }

    /// The mounts its container must have, and no other.
    #[must_use]
    pub fn mounts(&self) -> Vec<Mount> {
        let mount = |source: &str, destination: &str, is_written: bool| Mount {
            kind: "bind".to_owned(),
            source: format!("{}/{source}", self.folder),
            destination: destination.to_owned(),
            is_written,
        };
        vec![
            mount("init/passwd", "/etc/passwd", false),
            mount("init", "/fixture", false),
            mount("sock", "/sock", true),
        ]
    }
}

/// Whether `text` can be a set's id.
#[must_use]
pub fn is_set(text: &str) -> bool {
    text.len() == SET && digest::is_hex(text)
}

/// Whether `text` can be a copy's name.
#[must_use]
pub fn is_copy(text: &str) -> bool {
    (1..=NAME).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_lowercase())
}

/// Whether `name` is one a disposable database has.
#[must_use]
pub fn is_disposable(name: &str) -> bool {
    name.strip_prefix("parity_")
        .and_then(|rest| rest.split_once('_'))
        .is_some_and(|(set, copy)| is_set(set) && is_copy(copy))
}

/// How a container's log must be kept: one file of a megabyte.
#[must_use]
pub fn log() -> Log {
    let options = [("compress", "false"), ("max-file", "1"), ("max-size", "1m")];
    let options = options.map(|(name, value)| (name.to_owned(), value.to_owned()));
    Log {
        kind: "local".to_owned(),
        config: BTreeMap::from(options),
    }
}

/// The folders an instance has in memory, with their options.
#[must_use]
pub fn memory() -> BTreeMap<String, String> {
    let folders = [("/var/lib/postgresql", DATA), ("/tmp", PASSING)];
    BTreeMap::from(folders.map(|(name, options)| (name.to_owned(), options.to_owned())))
}

/// Whether `act` may be done to the copy at `place`, whose record is `record`, from what
/// was `seen` of it just now.
///
/// A fact is due once the record's stage was reached. One that is due and is missing or
/// different is a fault, and so is one that could not be there yet and is.
///
/// # Errors
///
/// The first fact that does not hold.
pub fn judge(place: &Place, record: &Record, seen: &Seen, act: Act) -> Result<Verdict, Fault> {
    recorded(place, record)?;
    if seen.watched > 0 && act != Act::Signal {
        return Err(Fault::of("process: one that may not be signaled runs"));
    }
    let Some(id) = &record.id else {
        return unrecorded(place, record, seen, act);
    };
    if seen.cid.as_ref() != Some(id) || !digest::is_one(id) {
        return Err(Fault::of("container id"));
    }
    if record.stage < Stage::Created {
        return Err(Fault::of("stage"));
    }
    let container = match &seen.docker {
        Docker::Silent => return Err(Fault::of("docker did not answer")),
        Docker::Unknown => return unknown(record, seen, act),
        Docker::Found(container) => container,
    };
    contained(place, record, container)?;
    if record.made.as_ref() != Some(&container.created) {
        return Err(Fault::of("creation time"));
    }
    witnessed(record, seen.journal.as_ref())?;
    let is_running = running(record, container, act)?;
    if is_running {
        alive(place, record, seen)?;
    }
    if seen.strangers > 0 {
        return Err(Fault::of("process: one runs that is in no record"));
    }
    if act == Act::Write && record.stage < Stage::Ready {
        return Err(Fault::of("stage: its making was cut short"));
    }
    Ok(Verdict::Owned(Owned {
        id: id.clone(),
        is_running,
    }))
}

/// Whether docker's own facts of `found` are the copy's, so that its instance may be asked.
#[must_use]
pub fn is_contained(place: &Place, record: &Record, found: &Container) -> bool {
    recorded(place, record).is_ok() && contained(place, record, found).is_ok()
}

/// Holds the record to the place it was read from.
fn recorded(place: &Place, record: &Record) -> Result<(), Fault> {
    if record.set != place.set || !is_set(&record.set) {
        return Err(Fault::of("set"));
    }
    if record.copy != place.copy || !is_copy(&record.copy) {
        return Err(Fault::of("copy"));
    }
    if !is_disposable(&record.database) {
        return Err(Fault::of("not a disposable name"));
    }
    if record.database != place.database() {
        return Err(Fault::of("database"));
    }
    if record.comment != place.comment() {
        return Err(Fault::of("comment"));
    }
    if record.image != IMAGE {
        return Err(Fault::of("image"));
    }
    staged(record)
}

/// Holds the record's stage to the facts it says it has: each is recorded with the stage it
/// comes with, in one write. The start alone is recorded before its stage, as soon as docker
/// has started the container.
fn staged(record: &Record) -> Result<(), Fault> {
    let has_started = record.stage >= Stage::Started;
    held(&[
        (
            "stage: it has no container yet, and names one",
            record.stage >= Stage::Created || record.id.is_none() && record.made.is_none(),
        ),
        (
            "stage: it has not started, and names its instance",
            has_started || record.instance.is_none(),
        ),
        ("start time", !has_started || record.started.is_some()),
        (
            "system identifier",
            !has_started || record.instance.is_some(),
        ),
    ])
}

/// Holds the record to the private one beside the sets. A line there is written just after
/// the record, so a kill between the two leaves it one step behind, and never ahead.
fn witnessed(record: &Record, journal: Option<&Journal>) -> Result<(), Fault> {
    let Some(journal) = journal else {
        return Err(Fault::of("private record: it does not name the copy"));
    };
    let is_early = journal.stage == Stage::Intended;
    let is_known = journal.id.is_some() && journal.id == record.id;
    held(&[
        ("label", journal.label == record.label),
        (
            "stage: the private record has another",
            journal.stage == record.stage || after(journal.stage, record.start) == record.stage,
        ),
        ("container id", is_known || is_early && journal.id.is_none()),
    ])
}

/// The stage that follows `stage` in the making of a copy that begins as `start`.
fn after(stage: Stage, start: Start) -> Stage {
    match stage {
        Stage::Intended => Stage::Created,
        Stage::Created => Stage::Started,
        Stage::Started => Stage::Named,
        Stage::Named => Stage::Migrated,
        Stage::Migrated if start != Start::Migrated => Stage::Users,
        Stage::Users if start == Start::Seeded => Stage::Seeded,
        Stage::Migrated | Stage::Users | Stage::Seeded | Stage::Ready => Stage::Ready,
    }
}

/// Whether docker made something at `created` later than it was `intended`.
fn is_later(created: &str, intended: &str) -> bool {
    let moment = |text: &str| text.parse::<Timestamp>().ok();
    match (moment(created), moment(intended)) {
        (Some(created), Some(intended)) => created > intended,
        _ => false,
    }
}

/// What may be done to a copy whose record has no id.
fn unrecorded(place: &Place, record: &Record, seen: &Seen, act: Act) -> Result<Verdict, Fault> {
    if record.stage > Stage::Intended {
        return Err(Fault::of("container id"));
    }
    if matches!(act, Act::Write | Act::RemoveStopped) {
        return Err(Fault::of("stage: its making was cut short"));
    }
    witnessed(record, seen.journal.as_ref())?;
    // Nothing of ours starts a process before its container is recorded.
    if seen.strangers > 0 || seen.running > 0 || !record.processes.is_empty() {
        return Err(Fault::of("process: one runs that is in no record"));
    }
    let container = match &seen.labeled {
        Labeled::Unasked | Labeled::Silent => return Err(Fault::of("docker did not answer")),
        Labeled::Nowhere if seen.cid.is_none() => return Ok(Verdict::Bare),
        Labeled::Nowhere => return Err(Fault::of("container id")),
        Labeled::One(container) => container,
        Labeled::Many(_) => return Err(Fault::of("label: more than one container has it")),
    };
    if seen.cid.as_ref().is_some_and(|cid| *cid != container.id) || !digest::is_one(&container.id) {
        return Err(Fault::of("container id"));
    }
    contained(place, record, container)?;
    // Nothing of ours starts a container before its id is recorded.
    if container.status != "created" {
        return Err(Fault::of("status"));
    }
    Ok(Verdict::Adopt {
        id: container.id.clone(),
        made: container.created.clone(),
    })
}

/// What may be done to a copy whose recorded id docker does not know.
fn unknown(record: &Record, seen: &Seen, act: Act) -> Result<Verdict, Fault> {
    witnessed(record, seen.journal.as_ref())?;
    if !matches!(act, Act::Signal | Act::Remove | Act::RemoveStopped) {
        return Err(Fault::of("container: docker does not know it"));
    }
    match &seen.labeled {
        Labeled::Unasked | Labeled::Silent => Err(Fault::of("docker did not answer")),
        Labeled::One(_) | Labeled::Many(_) => Err(Fault::of("container id")),
        Labeled::Nowhere if seen.strangers > 0 => {
            Err(Fault::of("process: one runs that is in no record"))
        }
        Labeled::Nowhere => Ok(Verdict::Absent),
    }
}

/// Holds a container to the record and to what every one of ours is given.
fn contained(place: &Place, record: &Record, found: &Container) -> Result<(), Fault> {
    let mut mounts = found.mounts.clone();
    mounts.sort_by(|one, other| one.destination.cmp(&other.destination));
    let drops = Some(vec!["ALL".to_owned()]);
    let secured = Some(vec!["no-new-privileges".to_owned()]);
    let facts = [
        (
            "label",
            found.label.as_ref() == Some(&record.label) && !record.label.is_empty(),
        ),
        (
            "container id",
            record.id.as_ref().is_none_or(|id| *id == found.id),
        ),
        ("creation time", is_later(&found.created, &record.intended)),
        ("image", found.image == record.image),
        ("user", found.user == USER),
        ("network", found.network == "none"),
        ("ports", found.ports.as_ref().is_none_or(BTreeMap::is_empty)),
        ("restart", found.restart == "no"),
        ("read-only root", found.read_only),
        ("capabilities", found.cap_drop == drops),
        (
            "security options",
            found.security == secured && !found.privileged,
        ),
        (
            "memory",
            found.memory == record.memory && found.swap == record.memory && record.memory == MEMORY,
        ),
        ("processors", found.processors == PROCESSORS),
        ("process limit", found.processes == Some(PROCESSES)),
        ("folders in memory", found.tmpfs == Some(memory())),
        ("log settings", found.log == log()),
        ("removal", !found.auto_remove),
        ("mounts", mounts == place.mounts()),
    ];
    held(&facts)
}

/// Whether the container runs, when `act` may meet it as it is.
fn running(record: &Record, found: &Container, act: Act) -> Result<bool, Fault> {
    let is_same = record
        .started
        .as_ref()
        .is_none_or(|at| *at == found.started);
    match found.status.as_str() {
        "created" if record.started.is_some() => Err(Fault::of("status")),
        "created" if act == Act::RemoveStopped => Err(Fault::of("status: it never ran")),
        "created" => Ok(false),
        "running" | "exited" if !is_same => Err(Fault::of("start time")),
        "running" if act == Act::RemoveStopped => Err(Fault::of("status: it runs")),
        "running" => Ok(true),
        "exited" if record.started.is_none() => Err(Fault::of("start time")),
        "exited" if matches!(act, Act::Signal | Act::RemoveStopped) => Ok(false),
        "exited" => Err(Fault::of("stopped")),
        _ => Err(Fault::of("status")),
    }
}

/// Holds a running instance to the record.
fn alive(place: &Place, record: &Record, seen: &Seen) -> Result<(), Fault> {
    let Some(live) = &seen.live else {
        return Err(Fault::of("instance: it did not answer"));
    };
    let is_one = live.outside == live.inside;
    if !is_one
        || record
            .instance
            .as_ref()
            .is_some_and(|one| one.system != live.outside.system)
    {
        return Err(Fault::of("system identifier"));
    }
    if record
        .instance
        .as_ref()
        .is_some_and(|one| *one != live.outside)
    {
        return Err(Fault::of("instance start"));
    }
    let is_named = record.stage >= Stage::Named;
    // What the app has is later than the stage before it. A step cut short may have left
    // what the next stage has, and no more.
    held(&[
        (
            "stage: there is a database already",
            record.stage >= Stage::Started || live.databases.is_empty(),
        ),
        (
            "stage: there are tables already",
            is_named || live.tables == 0,
        ),
        (
            "stage: there are users already",
            record.stage >= Stage::Migrated || live.users == 0,
        ),
    ])?;
    match live.databases.as_slice() {
        [] if !is_named => {}
        [one] => {
            let comment = place.comment();
            let is_told = one.comment.as_ref().is_some_and(|text| *text == comment);
            let is_early = one.comment.is_none() && !is_named;
            held(&[
                ("database", one.name == record.database),
                ("database owner", one.owner == record.database),
                ("comment", is_told || is_early),
            ])?;
        }
        _ => return Err(Fault::of("database")),
    }
    held(&[
        ("password", live.is_let_in || live.databases.is_empty()),
        ("busy: another is connected", live.others == 0),
        (
            "busy: a process in no record is connected",
            live.labeled == 0 || seen.running > 0,
        ),
    ])
}

/// The first of `facts` that does not hold, as a fault.
fn held(facts: &[(&str, bool)]) -> Result<(), Fault> {
    match facts.iter().find(|(_, holds)| !holds) {
        Some((fact, _)) => Err(Fault::of(fact)),
        None => Ok(()),
    }
}
