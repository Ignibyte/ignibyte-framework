//! The frozen cases, run once on copies made for them, with what each expected, showed and
//! changed kept as [`crate::results`] reads it.
//!
//! The specs and helpers are the commit's own, held to the frozen manifest. Two instruments
//! stand beside them, a reporter and a preload for node, and speak through pipes: what a
//! command said may hold a mail and its link, and is on no disk.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use jiff::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::manifest::CASE;
use crate::manifest::Manifest;
use crate::output;
use crate::output::Reader;
use crate::plain;
use crate::plain::Names;
use crate::results;
use crate::results::Assertion;
use crate::results::Begun;
use crate::results::Closed;
use crate::results::Control;
use crate::results::Done;
use crate::results::Edge;
use crate::results::End;
use crate::results::Expected;
use crate::results::Fault;
use crate::results::Line;
use crate::results::Named;
use crate::results::Reported;
use crate::results::Results;
use crate::results::Round;
use crate::results::Run;
use crate::results::Scope;
use crate::results::Seen;
use crate::results::Step;
use crate::results::Verdict;
use crate::trial::copy;
use crate::trial::copy::Copy;
use crate::trial::effects;
use crate::trial::effects::State;
use crate::trial::effects::Told;
use crate::trial::fixture::Files;
use crate::trial::measured;
use crate::trial::owned::Act;
use crate::trial::owned::Clock;
use crate::trial::owned::Start;
use crate::trial::process;
use crate::trial::process::Settings;
use crate::trial::record;
use crate::trial::round;
use crate::trial::scan;
use crate::trial::set::Set;
use crate::trial::snapshot;
use crate::trial::snapshot::Raw;
use crate::trial::snapshot::Snapshot;

/// The product's model in the commit, by capability.
const MODEL: &str = "trial/product/capabilities/";

/// The helper that moves the server's clock. A case with it has a round of its own.
const CLOCK: &str = "clock.ts";

/// The copies of a run, one for each round.
const COPIES: [&str; 2] = ["casesa", "casesb"];

/// What tells of each case.
const REPORTER: &str = include_str!("reporter.cjs");

/// What tells of each command.
const WATCH: &str = include_str!("watch.cjs");

/// What makes a pipe.
const MKFIFO: &str = "/usr/bin/mkfifo";

/// What Linux is told so that reading an empty pipe does not wait (`O_NONBLOCK`).
const NO_WAIT: i32 = 0o4_000;

/// How long the runner may say nothing.
const QUIET: Duration = Duration::from_secs(120);

/// How often it is listened to.
const LOOK: Duration = Duration::from_millis(50);

/// How long is waited between two readings of a state.
const APART: Duration = Duration::from_millis(100);

/// How often a state is read until two readings are the same.
const READINGS: usize = 20;

/// The most bytes of one line of a pipe.
const LONGEST: usize = 16 << 20;

/// How many bytes of a pipe are read at once: as many as Linux keeps in one.
const PIPE: usize = 64 << 10;

/// The cases of a control, in the runner's order: one as it is, one with a planted
/// expectation, one the runner is stopped in, and one that is never reached.
const CONTROLS: [&str; 4] = [
    "keep-notes/another-users-note.spec.ts",
    "keep-notes/changed-underneath.spec.ts",
    "keep-notes/write-a-note.spec.ts",
    "log-parcel/in-order.spec.ts",
];

/// What was in the second of them, and what is planted there.
const PLANTED: [&str; 2] = ["toHaveText('Saved first')", "toHaveText('Saved second')"];

/// The words a failure by it tells.
const TELLS: &str = "Saved second";

/// Where the runner leaves what is of a case, under the copy's folder.
const LEFT: [&str; 3] = ["app", "target", "scenarios"];

/// The step of the third in which the runner is stopped.
const STOPPED: &str = "search the list for it";

/// What is asked for.
#[derive(Debug)]
pub(super) struct Asked {
    /// The new folder.
    pub(super) out: PathBuf,
    /// Whether it is a control.
    pub(super) is_control: bool,
    /// The folder of the attempt before it, or none.
    pub(super) after: Option<PathBuf>,
}

/// What the reporter tells.
#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event {
    /// The runner found these tests.
    List(List),
    /// A case began.
    Begun {
        /// Its file.
        file: String,
        /// How often it was run before.
        retry: u32,
    },
    /// A step began.
    Step {
        /// Its words.
        name: String,
    },
    /// A step ended.
    Stepped {
        /// Its words.
        name: String,
        /// How long it took.
        ms: f64,
        /// Whether it held.
        held: bool,
    },
    /// An assertion was made.
    Assertion {
        /// The step it is in.
        step: Option<String>,
        /// Its words.
        said: String,
        /// Whether it held.
        held: bool,
    },
    /// The case ended, and the runner waits.
    Ended(Ended),
    /// It waited too long.
    Unheld,
    /// Something went wrong outside of a case.
    Error {
        /// What.
        said: String,
    },
    /// The runner is done.
    Over {
        /// Its word for the whole.
        status: String,
    },
}

/// What the runner found, and by which rules it runs it.
#[derive(Deserialize)]
struct List {
    /// How many projects there are.
    projects: usize,
    /// How many workers.
    workers: usize,
    /// How often a case is run again.
    retries: usize,
    /// How long one may take, in milliseconds.
    timeout: u64,
    /// The tests, in order.
    tests: Vec<Found>,
}

/// A test the runner found.
#[derive(Deserialize)]
struct Found {
    /// Its file.
    file: String,
    /// Its title.
    title: String,
}

/// How a case ended.
#[derive(Deserialize)]
struct Ended {
    /// Its file.
    file: String,
    /// The runner's word for it.
    status: String,
    /// How often it was run before.
    retry: u32,
    /// How long it took.
    ms: f64,
    /// What went wrong.
    errors: Vec<String>,
    /// What it noted.
    notes: Vec<String>,
    /// The files it left.
    left: Vec<String>,
}

/// A pipe that is listened to. What passes through it is on no disk.
struct Pipe {
    /// Its place.
    path: PathBuf,
    /// Its reading end.
    file: File,
    /// The start of a line whose end did not come yet.
    rest: Vec<u8>,
}

/// What the runner and its instruments say.
struct Pipes {
    /// The reporter's.
    events: Pipe,
    /// The preload's.
    commands: Pipe,
    /// The runner's own report, which it writes at its end.
    report: Pipe,
}

/// Playwright's own report, as far as it is read. The rest may hold what a command said.
#[derive(Deserialize)]
struct Report {
    /// Its files.
    suites: Vec<Suite>,
}

/// A file of Playwright's report.
#[derive(Deserialize)]
struct Suite {
    /// Its name.
    file: String,
    /// Its tests.
    specs: Vec<Spec>,
}

/// A test of Playwright's report.
#[derive(Deserialize)]
struct Spec {
    /// It, once for each project.
    tests: Vec<Test>,
}

/// A test in one project.
#[derive(Deserialize)]
struct Test {
    /// Each time it was run.
    results: Vec<Attempt>,
}

/// One run of a test.
#[derive(Deserialize)]
struct Attempt {
    /// How it ended.
    status: String,
    /// How often it was run before.
    retry: u32,
    /// How long it took.
    duration: f64,
    /// When it began.
    #[serde(rename = "startTime")]
    began: Timestamp,
}

/// What every round of a run stands on.
struct Stands<'run> {
    /// The frozen manifest.
    manifest: &'run Manifest,
    /// Its digest.
    digest: String,
    /// The frozen case tree, by the names its files have in it.
    files: Files,
    /// What the product's model tells of each case.
    model: BTreeMap<String, Expected>,
    /// The rounds and their cases.
    rounds: Vec<(&'static str, Vec<String>)>,
    /// The digest of the attempt before.
    after: Option<String>,
    /// Which attempt this is.
    attempt: u32,
    /// Whether it is a control.
    is_control: bool,
}

/// A round that is set out.
struct Laid<'copy, 'set> {
    /// The copy it runs on.
    copy: &'copy Copy<'set>,
    /// Its name.
    name: &'static str,
    /// The files beside the config, as they stand there.
    files: Files,
    /// The environment of the runner.
    settings: Settings,
}

/// The run as it is written.
struct Keeping {
    /// Its folder.
    folder: PathBuf,
    /// The user of the checkout.
    owner: u32,
    /// The revision the fixture is of.
    revision: String,
    /// The random names it met.
    names: Names,
    /// How many cases ended.
    ended: usize,
}

/// A case that is open.
struct Open {
    /// Its name.
    case: String,
    /// The steps that ended.
    steps: Vec<Done>,
    /// Its assertions, in the runner's own words.
    assertions: Vec<Assertion>,
    /// The commands it ran.
    commands: Vec<Told>,
}

/// How a round ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Each case ended.
    Whole,
    /// It was stopped, as a control asks.
    Stopped,
}

/// Runs what is `asked` for on copies of `set`, and gives the run's folder.
pub(super) fn run(set: &Set, asked: &Asked) -> Result<PathBuf, Error> {
    // The place first: nothing is started for a run that could not be kept.
    output::may_write(&asked.out, Reader::Owner, &set.root)?;
    let before = asked.after.as_deref().map(Results::read).transpose()?;
    let copies = set.copies()?;
    if let Some(name) = COPIES
        .iter()
        .find(|name| copies.iter().any(|one| one == *name))
    {
        return Err(Error::Refused(format!("copy: {name} is there already")));
    }
    let read = Manifest::read(&set.root.join(set.fixture.manifest()))?;
    let stands = Stands::new(set, &read.manifest, &read.sha256, asked, before.as_ref())?;
    record::folder(&asked.out)?;
    let folder = asked
        .out
        .canonicalize()
        .map_err(Error::io("read", &asked.out))?;
    let mut keeping = Keeping {
        folder: folder.clone(),
        owner: set.owner,
        revision: set.fixture.commit.clone(),
        names: Names::default(),
        ended: 0,
    };
    let mut way = Way::Whole;
    for ((name, cases), its) in stands.rounds.iter().zip(COPIES) {
        let copy = Copy::new(set, its)?;
        let done = copy
            .make(Start::Migrated, copy::behind(set.fixture.start)?, None)
            .and_then(|_| stands.round(&copy, name, cases, &mut keeping));
        // The copy goes whatever came of it, and with it all that was said there.
        let gone = let_go(&copy);
        if let Err(error) = &done {
            keeping.fault(error)?;
        }
        way = done?;
        gone?;
    }
    if way == Way::Whole {
        keeping.line(&Line::End(End {
            at: Timestamp::now(),
            cases: keeping.ended,
        }))?;
    }
    Ok(folder)
}

/// Removes `copy`, or records why it is left.
fn let_go(copy: &Copy<'_>) -> Result<(), Error> {
    if copy.folder.symlink_metadata().is_err() {
        return Ok(());
    }
    match copy.remove(Act::Remove) {
        Ok(_) => Ok(()),
        Err(Error::Refused(fact)) => {
            copy.left(&fact)?;
            let name = copy.name();
            Err(Error::Failed(format!("the copy {name} is left: {fact}")))
        }
        Err(error) => Err(error),
    }
}

impl<'run> Stands<'run> {
    /// What the run `asked` for stands on, held together before anything is started.
    fn new(
        set: &Set,
        manifest: &'run Manifest,
        sum: &str,
        asked: &Asked,
        before: Option<&Results>,
    ) -> Result<Self, Error> {
        let refused = |fact: String| Err(Error::Refused(format!("manifest: {fact}")));
        if !set.fixture.is_its_manifest(sum) {
            return refused("it is not the one this tool was built with".to_owned());
        }
        let settles = measured::settles();
        let mut absent = manifest.absent.iter();
        if let Some(one) = absent.find(|one| !settles.contains_key(&one.name)) {
            return refused(format!("nothing settles its {}", one.name));
        }
        let frozen = &set.fixture.commit;
        let mut repositories = manifest.repositories.iter();
        let Some(its) = repositories.find(|one| one.commit == *frozen) else {
            return refused("it is of another revision than the fixture".to_owned());
        };
        let laid: BTreeSet<&String> = set.fixture.changed.iter().map(|one| &one.path).collect();
        if its.local.iter().collect::<BTreeSet<_>>() != laid {
            return refused("other files are laid over the revision than the fixture's".to_owned());
        }
        let app = set.fixture.app(&set.root)?;
        let mut files = Files::new();
        for source in &manifest.tree {
            let bytes = app.get(&source.path);
            let digest = bytes.map(|bytes| plain::declared(bytes));
            match bytes {
                Some(bytes) if digest == Some(format!("sha256:{}", source.sha256)) => {
                    files.insert(source.name.clone(), bytes.clone());
                }
                _ => return refused(format!("its {} is another", source.name)),
            }
        }
        let has_clock = |name: &str| {
            let its = manifest.cases.iter().find(|one| one.name == name);
            its.is_some_and(|one| one.files.iter().any(|file| file == CLOCK))
        };
        let all = manifest.cases.iter().map(|one| one.name.clone());
        let (clocked, shared): (Vec<String>, Vec<String>) = all.partition(|name| has_clock(name));
        let rounds = if asked.is_control {
            vec![("control", CONTROLS.map(str::to_owned).to_vec())]
        } else {
            vec![("shared", shared), ("clocked", clocked)]
        };
        let attempt = match before {
            Some(one) => one.run.attempt.checked_add(1),
            None => Some(1),
        };
        let Some(attempt) = attempt else {
            return Err(Error::Refused("after: it has no next attempt".to_owned()));
        };
        let model = model(&app)?;
        let mut cases = rounds.iter().flat_map(|(_, cases)| cases);
        if let Some(case) = cases.find(|case| !model.contains_key(*case)) {
            return refused(format!("the model does not tell of {case}"));
        }
        Ok(Self {
            manifest,
            digest: format!("sha256:{sum}"),
            files,
            model,
            rounds,
            after: before.map(|one| one.digest.clone()),
            attempt,
            is_control: asked.is_control,
        })
    }

    /// Runs the round `name` with `cases` on `copy`.
    fn round(
        &self,
        copy: &Copy<'_>,
        name: &'static str,
        cases: &[String],
        keeping: &mut Keeping,
    ) -> Result<Way, Error> {
        let set = copy.set;
        let base = set.path.join("base/trial");
        // The build's config and helpers are the frozen ones too, or nothing is run.
        let mut files = round::helpers(copy, &base)?;
        for case in cases {
            let bytes = self.files.get(case).cloned();
            let bytes = bytes.ok_or_else(|| Error::Failed(format!("there is no {case}")))?;
            files.insert(case.clone(), bytes);
        }
        let control = self.is_control.then(|| plant(&mut files)).transpose()?;
        round::set_out(&base, &copy.folder.join("app"), &files)?;
        let Clock::Behind(distance) = copy.record()?.clock else {
            return Err(Error::Failed("the copy's clock does not run".to_owned()));
        };
        let laid = Laid {
            copy,
            name,
            files,
            settings: instrumented(copy, distance)?,
        };
        keeping.names.keep_back(copy.secrets()?, places(set, copy)?);
        let order = laid.list(&base)?;
        let sorted = |cases: &[String]| {
            let mut cases = cases.to_vec();
            cases.sort();
            cases
        };
        if sorted(cases) != sorted(&order) {
            return Err(Error::Failed(
                "the runner found other cases than were asked for".to_owned(),
            ));
        }
        if keeping.is_new() {
            let run = self.run(&laid, &order, control)?;
            keeping.line(&Line::Run(Box::new(run)))?;
        }
        laid.run(&base, &order, self, keeping)
    }

    /// What the run says it stands on, as its first round is `laid` in `order`.
    fn run(
        &self,
        laid: &Laid<'_, '_>,
        order: &[String],
        control: Option<Control>,
    ) -> Result<Run, Error> {
        let copy = laid.copy;
        let rounds = self.rounds.iter().map(|(name, cases)| {
            let cases = if *name == laid.name { order } else { cases };
            Round {
                name: (*name).to_owned(),
                cases: cases.to_vec(),
            }
        });
        let names: Vec<&str> = laid.settings.keys().map(String::as_str).collect();
        let instruments = [("reporter", REPORTER), ("preload", WATCH)];
        let aside = effects::ASIDE.map(|(name, why)| (name.to_owned(), why.to_owned()));
        Ok(Run {
            format: results::FORMAT.to_owned(),
            engine: self.manifest.engine.clone(),
            scope: Scope::Application,
            manifest: self.digest.clone(),
            revision: format!("git:{}", copy.set.fixture.commit),
            attempt: self.attempt,
            after: self.after.clone(),
            at: Timestamp::now(),
            control,
            conditions: measured::conditions(copy)?,
            own: measured::own(copy, &names, &instruments)?,
            settles: measured::settles(),
            records: effects::RECORDS.map(str::to_owned).to_vec(),
            aside: aside.into(),
            order: rounds.collect(),
        })
    }
}

/// What the product's model in `app` tells of each case, by the name of its file.
fn model(app: &Files) -> Result<BTreeMap<String, Expected>, Error> {
    /// The part of a capability that is read.
    #[derive(Deserialize)]
    struct Capability {
        /// Its scenarios.
        #[serde(default)]
        scenario: Vec<Scenario>,
    }
    /// A scenario of it.
    #[derive(Deserialize)]
    struct Scenario {
        /// Its id.
        id: String,
        /// What it starts from.
        starts: String,
        /// What is done.
        steps: Vec<String>,
        /// What comes of it.
        outcome: String,
    }
    let mut told = BTreeMap::new();
    for (path, bytes) in app {
        let name = path.strip_prefix(MODEL);
        let Some(name) = name.and_then(|name| name.strip_suffix(".toml")) else {
            continue;
        };
        let text = String::from_utf8_lossy(bytes);
        let capability: Capability = toml::from_str(&text)
            .map_err(|error| Error::Failed(format!("{path} cannot be read: {error}")))?;
        for one in capability.scenario {
            let expected = Expected {
                starts: one.starts,
                steps: one.steps,
                outcome: one.outcome,
            };
            told.insert(format!("{name}/{}{CASE}", one.id), expected);
        }
    }
    Ok(told)
}

/// Plants the wrong expectation in the control's second case.
fn plant(files: &mut Files) -> Result<Control, Error> {
    let [sound, planted, stopped, _] = CONTROLS;
    let [was, is] = PLANTED;
    let bytes = files.get_mut(planted);
    let bytes = bytes.ok_or_else(|| Error::Failed(format!("there is no {planted}")))?;
    let text = String::from_utf8_lossy(bytes).into_owned();
    if text.matches(was).count() != 1 {
        return Err(Error::Failed(format!(
            "{planted} does not have `{was}` once"
        )));
    }
    *bytes = text.replace(was, is).into_bytes();
    Ok(Control {
        sound: sound.to_owned(),
        planted: planted.to_owned(),
        was: was.to_owned(),
        is: is.to_owned(),
        told: TELLS.to_owned(),
        stopped: stopped.to_owned(),
    })
}

/// The machine's own folders, each with what is written for it.
fn places(set: &Set, copy: &Copy<'_>) -> Result<Vec<(String, String)>, Error> {
    let home =
        std::env::home_dir().ok_or_else(|| Error::Failed("this user has no home".to_owned()))?;
    let all = [
        (copy.folder.as_path(), "<copy>"),
        (set.path.as_path(), "<set>"),
        (set.root.as_path(), "<checkout>"),
        (home.as_path(), "<home>"),
    ];
    Ok(all
        .map(|(place, word)| (place.display().to_string(), word.to_owned()))
        .to_vec())
}

/// The environment of the runner with both instruments, on a copy `distance` milliseconds
/// behind the host.
fn instrumented(copy: &Copy<'_>, distance: i64) -> Result<Settings, Error> {
    let mut settings = round::settings(copy, Some(distance))?;
    let (init, passing) = (copy.folder.join("init"), copy.folder.join("tmp"));
    record::file(&init.join("reporter.cjs"), REPORTER.as_bytes())?;
    let watch = init.join("watch.cjs");
    record::file(&watch, WATCH.as_bytes())?;
    record::folder(&passing.join("go"))?;
    let options = settings.entry("NODE_OPTIONS".to_owned()).or_default();
    options.push_str(" --require=");
    options.push_str(&watch.display().to_string());
    let place = |name: &str| passing.join(name).display().to_string();
    let own = [
        ("PARITY_EVENTS", place("events")),
        ("PARITY_COMMANDS", place("commands")),
        ("PARITY_GO", place("go")),
        ("PLAYWRIGHT_JSON_OUTPUT_FILE", place("report")),
        // The runner writes no page's text of a failure.
        ("PLAYWRIGHT_NO_COPY_PROMPT", "1".to_owned()),
    ];
    settings.extend(own.map(|(name, value)| (name.to_owned(), value)));
    Ok(settings)
}

impl Pipe {
    /// A new one at `path`, its owner's alone, open for reading.
    fn new(path: &Path) -> Result<Self, Error> {
        let status = Command::new(MKFIFO)
            .args(["-m", "600"])
            .arg(path)
            .env_clear()
            .status()
            .map_err(Error::io("run", MKFIFO))?;
        if !status.success() {
            return Err(Error::Failed("a pipe cannot be made".to_owned()));
        }
        // Open for writing too, so that it does not end when a writer goes.
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(NO_WAIT)
            .open(path)
            .map_err(Error::io("open", path))?;
        Ok(Self {
            path: path.to_path_buf(),
            file,
            rest: Vec::new(),
        })
    }

    /// Takes what came.
    fn drained(&mut self) -> Result<(), Error> {
        let mut part = vec![0; PIPE];
        loop {
            match self.file.read(&mut part) {
                Ok(0) => return Ok(()),
                Ok(count) => {
                    let came = part.get(..count).unwrap_or_default();
                    self.rest.extend_from_slice(came);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(Error::io("read", "a pipe")(error)),
            }
            if self.rest.len() > LONGEST {
                return Err(Error::Failed("an instrument says too much".to_owned()));
            }
        }
    }

    /// The whole lines that came, each read as a `T`. Of one that cannot be read, nothing is
    /// told but that: it may hold anything.
    fn told<T: DeserializeOwned>(&mut self) -> Result<Vec<T>, Error> {
        self.drained()?;
        let mut lines = Vec::new();
        while let Some(at) = self.rest.iter().position(|byte| *byte == b'\n') {
            let after = self.rest.split_off(at + 1);
            let line = std::mem::replace(&mut self.rest, after);
            let line = serde_json::from_slice(&line)
                .map_err(|_| Error::Failed("an instrument cannot be understood".to_owned()))?;
            lines.push(line);
        }
        Ok(lines)
    }
}

impl Laid<'_, '_> {
    /// The place of `name` among the copy's passing files.
    fn passing(&self, name: &str) -> PathBuf {
        self.copy.folder.join("tmp").join(name)
    }

    /// The cases the runner finds, in its order, with nothing run.
    fn list(&self, base: &Path) -> Result<Vec<String>, Error> {
        let (list, status) = self.heard(base, &["--list"], |pipes, child| {
            let began = Instant::now();
            let mut list = None;
            loop {
                let status = process::ended(child, LOOK)?;
                pipes.report.drained()?;
                for event in pipes.events.told()? {
                    if let Event::List(one) = event {
                        list = Some(one);
                    }
                }
                if status.is_some() || began.elapsed() > QUIET {
                    return Ok((list, status));
                }
            }
        })?;
        let is_done = status.is_some_and(|status| status.success());
        let list = list
            .filter(|_| is_done)
            .ok_or_else(|| Error::Failed("the runner lists nothing".to_owned()))?;
        let is_named = |one: &Found| one.file == format!("{}{CASE}", one.title);
        let rules = (list.projects, list.workers, list.retries, list.timeout);
        if rules != (1, 1, 0, 30_000) || !list.tests.iter().all(is_named) {
            return Err(Error::Failed(
                "the runner does not list by the frozen config".to_owned(),
            ));
        }
        Ok(list.tests.into_iter().map(|one| one.file).collect())
    }

    /// Runs Playwright with `more` and does `during`, which hears the pipes. Whatever
    /// comes of it, the runner is stopped, and nothing it said is left.
    fn heard<T>(
        &self,
        base: &Path,
        more: &[&str],
        during: impl FnOnce(&mut Pipes, &mut Child) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let copy = self.copy;
        copy.owned(Act::Write)?;
        let mut pipes = Pipes {
            events: Pipe::new(&self.passing("events"))?,
            commands: Pipe::new(&self.passing("commands"))?,
            report: Pipe::new(&self.passing("report"))?,
        };
        let reporter = copy.folder.join("init/reporter.cjs");
        let reporter = format!("json,{}", reporter.display());
        let mut command = round::runner(copy, base, &self.settings, &reporter)?;
        command.args(more);
        let log = copy.new_log("cases")?;
        let mut child = copy.spawned(command, &log)?;
        let done = during(&mut pipes, &mut child);
        // Nothing is touched while something of it may still run. The copy's own removal
        // is then refused as well, or takes all of it.
        copy.halt(&mut child)?;
        // The runner's own words may be a command's.
        record::log(&log, copy.set.owner)?
            .set_len(0)
            .map_err(Error::io("empty", &log))?;
        for pipe in [&pipes.events, &pipes.commands, &pipes.report] {
            fs::remove_file(&pipe.path).map_err(Error::io("remove", &pipe.path))?;
        }
        self.swept()?;
        done
    }

    /// Removes what the runner left of its cases, when it is there and each folder on the way
    /// is the copy's own and no link.
    fn swept(&self) -> Result<(), Error> {
        let copy = self.copy;
        record::held(&copy.folder, copy.set.owner)?;
        let target = copy.folder.join("app/target");
        if [&target, &target.join("scenarios")]
            .into_iter()
            .any(|path| path.symlink_metadata().is_err())
        {
            return Ok(());
        }
        let left = record::above(&copy.folder, &LEFT, copy.set.owner)?;
        fs::remove_dir_all(&left).map_err(Error::io("remove", &left))
    }

    /// Writes what the runner itself reported of the round's cases, and of its report `text`
    /// nothing else.
    fn reported(&self, text: &[u8], keeping: &Keeping) -> Result<results::File, Error> {
        let report: Report = serde_json::from_slice(text)
            .map_err(|_| Error::Failed("the runner's own report cannot be read".to_owned()))?;
        let mut all = Vec::new();
        for suite in report.suites {
            let tests = suite.specs.into_iter().flat_map(|spec| spec.tests);
            for one in tests.flat_map(|test| test.results) {
                all.push(Reported {
                    case: suite.file.clone(),
                    status: one.status,
                    retry: one.retry,
                    began: one.began,
                    ms: effects::whole(one.duration),
                });
            }
        }
        all.sort_by_key(|one| one.began);
        let text = serde_json::to_string_pretty(&all)
            .map_err(|error| Error::Failed(format!("the report cannot be written: {error}")))?;
        let path = format!("rounds/{}-runner.json", self.name);
        keeping.file(&path, &format!("{text}\n"))
    }

    /// The copy's state, read until two readings are the same, and whether they were.
    fn settled(&self) -> Result<(State, bool), Error> {
        let mut last = self.state()?;
        for _ in 0..READINGS {
            thread::sleep(APART);
            let next = self.state()?;
            if next == last {
                return Ok((next, true));
            }
            last = next;
        }
        Ok((last, false))
    }

    /// The copy's state now.
    fn state(&self) -> Result<State, Error> {
        let raw = Raw::read(&self.copy.ask(snapshot::QUESTIONS)?)?;
        let files = snapshot::stored(&self.copy.folder.join("app"))?;
        Ok(State { raw, files })
    }

    /// Writes the masked state to the run, as what the round began or ended with.
    fn edge(&self, name: &str, keeping: &mut Keeping) -> Result<Edge, Error> {
        let copy = self.copy;
        let lines = copy.ask(snapshot::QUESTIONS)?;
        let files = snapshot::stored(&copy.folder.join("app"))?;
        let state = Snapshot::new(&copy.set.fixture, &copy.set.fixture.inputs(), &lines, files)?;
        let unwritten = |error| Error::Failed(format!("the state cannot be written: {error}"));
        let mut state = serde_json::to_value(state).map_err(unwritten)?;
        keeping.names.json(&mut state);
        let text = serde_json::to_string_pretty(&state).map_err(unwritten)?;
        let path = format!("rounds/{}-{name}.json", self.name);
        Ok(Edge {
            round: self.name.to_owned(),
            file: keeping.file(&path, &format!("{text}\n"))?,
        })
    }

    /// Runs the round's cases in `order`, and writes each thing it learns when it does.
    fn run(
        &self,
        base: &Path,
        order: &[String],
        stands: &Stands<'_>,
        keeping: &mut Keeping,
    ) -> Result<Way, Error> {
        let start = self.edge("before", keeping)?;
        keeping.line(&Line::Round(start))?;
        let (way, report) = self.heard(base, &[], |pipes, child| {
            let mut following = Following {
                laid: self,
                stands,
                left: order.to_vec(),
                state: self.settled()?.0,
                since: self.copy.now()?,
                open: None,
                ended: 0,
                is_passed: true,
                over: None,
            };
            following.left.reverse();
            let way = following.follow(keeping, pipes, child)?;
            pipes.report.drained()?;
            Ok((way, std::mem::take(&mut pipes.report.rest)))
        })?;
        if way == Way::Whole {
            let end = self.edge("after", keeping)?;
            let runner = self.reported(&report, keeping)?;
            keeping.line(&Line::Closed(Closed {
                round: end.round,
                file: end.file,
                runner,
            }))?;
        }
        Ok(way)
    }
}

/// A round while its runner is followed.
struct Following<'run> {
    /// The round.
    laid: &'run Laid<'run, 'run>,
    /// What the run stands on.
    stands: &'run Stands<'run>,
    /// The cases that did not begin yet, the next one last.
    left: Vec<String>,
    /// The state the last case left.
    state: State,
    /// The app's time then.
    since: Timestamp,
    /// The case that is open.
    open: Option<Open>,
    /// How many cases of the round ended.
    ended: usize,
    /// Whether each of them passed.
    is_passed: bool,
    /// The runner's last word.
    over: Option<String>,
}

/// An error of the harness's own.
fn failed<T>(what: &str) -> Result<T, Error> {
    Err(Error::Failed(what.to_owned()))
}

impl Following<'_> {
    /// Follows the runner from its first case to its last.
    fn follow(
        &mut self,
        keeping: &mut Keeping,
        pipes: &mut Pipes,
        child: &mut Child,
    ) -> Result<Way, Error> {
        // A command may be told of just before the case it is of.
        let mut waiting: Vec<Told> = Vec::new();
        let mut heard = Instant::now();
        loop {
            self.laid.copy.known()?;
            // Asked before the pipes are read, so that a last word is not missed.
            let status = process::ended(child, Duration::ZERO)?;
            let told: Vec<Event> = pipes.events.told()?;
            let ran: Vec<Told> = pipes.commands.told()?;
            pipes.report.drained()?;
            if !told.is_empty() || !ran.is_empty() {
                heard = Instant::now();
            }
            waiting.extend(ran);
            for event in told {
                if let Event::Ended(end) = event {
                    // The runner waits now, so no command is told of any more.
                    self.ended(keeping, &end, std::mem::take(&mut waiting))?;
                    heard = Instant::now();
                } else if self.heard(keeping, event)? == Way::Stopped {
                    return Ok(Way::Stopped);
                }
            }
            if let Some(status) = status {
                if !waiting.is_empty() {
                    return failed("a command was run outside of a case");
                }
                self.closed(status)?;
                return Ok(Way::Whole);
            }
            if heard.elapsed() > QUIET {
                return failed("the runner says nothing any more");
            }
            thread::sleep(LOOK);
        }
    }

    /// Takes what the runner tells of, but for the end of a case.
    fn heard(&mut self, keeping: &mut Keeping, event: Event) -> Result<Way, Error> {
        match (event, &mut self.open) {
            (Event::List(_), None) => {}
            (Event::Begun { file, retry: 0 }, None) => {
                if self.left.pop().as_ref() != Some(&file) {
                    return failed("the runner has another order than it listed");
                }
                keeping.begun(&file, &self.laid.files, self.stands.manifest)?;
                self.open = Some(Open {
                    case: file,
                    steps: Vec::new(),
                    assertions: Vec::new(),
                    commands: Vec::new(),
                });
            }
            (Event::Step { name }, Some(open)) => {
                let [_, _, stopped, _] = CONTROLS;
                let is_last = self.stands.is_control && open.case == stopped && name == STOPPED;
                keeping.line(&Line::Step(Step {
                    case: open.case.clone(),
                    name,
                }))?;
                if is_last {
                    return Ok(Way::Stopped);
                }
            }
            (Event::Stepped { name, ms, held }, Some(open)) => open.steps.push(Done {
                name,
                held,
                ms: effects::whole(ms),
            }),
            (Event::Assertion { step, said, held }, Some(open)) => {
                open.assertions.push(Assertion { step, said, held });
            }
            (Event::Over { status }, None) => self.over = Some(status),
            (Event::Unheld, _) => return failed("the runner did not wait"),
            (Event::Error { said }, _) => {
                let (said, _) = keeping.names.clean(&effects::bare(&said));
                let said = said.lines().next().unwrap_or_default();
                return failed(&format!("outside of a case: {said}"));
            }
            _ => return failed("the runner says something out of its order"),
        }
        Ok(Way::Whole)
    }

    /// Takes the end of the open case, which ran `commands`, and lets the runner go on.
    fn ended(
        &mut self,
        keeping: &mut Keeping,
        end: &Ended,
        commands: Vec<Told>,
    ) -> Result<(), Error> {
        let laid = self.laid;
        let open = self.open.take();
        let Some(mut open) = open.filter(|open| open.case == end.file && end.retry == 0) else {
            return failed("a case ended that is not open");
        };
        open.commands = commands;
        let (after, is_settled) = laid.settled()?;
        let until = laid.copy.now()?;
        let expected = self.stands.model.get(&open.case).cloned();
        let expected = expected
            .ok_or_else(|| Error::Failed(format!("the model does not tell of {}", open.case)))?;
        let within = [self.since, until];
        let mut seen = keeping.seen(open, end, expected, within, [&self.state, &after])?;
        if !is_settled {
            seen.unread.push("its state did not settle".to_owned());
        }
        self.is_passed &= seen.verdict == Verdict::Pass;
        keeping.kept(laid.copy, seen, &end.left)?;
        laid.swept()?;
        (self.state, self.since) = (after, until);
        self.ended += 1;
        let go = laid.passing("go").join(self.ended.to_string());
        record::file(&go, b"")
    }

    /// Holds the runner's last word and its exit to what was seen of its cases.
    fn closed(&self, status: ExitStatus) -> Result<(), Error> {
        let word = if self.is_passed { "passed" } else { "failed" };
        if self.open.is_some() || !self.left.is_empty() {
            return failed("the runner ended before its cases");
        }
        if self.over.as_deref() != Some(word) || status.success() != self.is_passed {
            return failed("the runner's last word is not what its cases say");
        }
        Ok(())
    }
}

impl Keeping {
    /// Whether nothing was written yet.
    fn is_new(&self) -> bool {
        !self.folder.join(results::RUN).exists()
    }

    /// Adds `line` to the run, once it is shown to hold nothing private.
    fn line(&self, line: &Line) -> Result<(), Error> {
        let text = serde_json::to_string(line)
            .map_err(|error| Error::Failed(format!("a line cannot be written: {error}")))?;
        // The one long value of a run that is no digest is the revision the fixture is of.
        let looked = scan::known(&text, &self.revision);
        if let Some(what) = self.names.found(&looked) {
            return failed(&format!("a line would hold {what}, and is not kept"));
        }
        let path = self.folder.join(results::RUN);
        let mut file = record::log(&path, self.owner)?;
        writeln!(file, "{text}")
            .and_then(|()| file.sync_all())
            .map_err(Error::io("write", &path))
    }

    /// Writes the new file `path` of the run, once `text` is shown to hold nothing private.
    fn file(&self, path: &str, text: &str) -> Result<results::File, Error> {
        if let Some(what) = self.names.found(text) {
            return failed(&format!("{path} would hold {what}, and is not kept"));
        }
        self.bytes(path, text.as_bytes())
    }

    /// Writes the new file `path` of the run.
    fn bytes(&self, path: &str, bytes: &[u8]) -> Result<results::File, Error> {
        let mut folder = self.folder.clone();
        let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
        for part in folders.split('/') {
            folder.push(part);
            if folder.symlink_metadata().is_err() {
                record::folder(&folder)?;
            }
        }
        record::held(&folder, self.owner)?;
        record::file(&folder.join(name), bytes)?;
        Ok(results::File {
            path: path.to_owned(),
            digest: plain::declared(bytes),
        })
    }

    /// Writes what went wrong of the harness, when the run is there to be written to.
    fn fault(&mut self, error: &Error) -> Result<(), Error> {
        if self.is_new() {
            return Ok(());
        }
        let (said, _) = self.names.clean(&error.to_string());
        self.line(&Line::Fault(Fault { said }))
    }

    /// Writes that `case` began, with the files it was given.
    fn begun(&self, case: &str, files: &Files, manifest: &Manifest) -> Result<(), Error> {
        let its = manifest.cases.iter().find(|one| one.name == case);
        let its = its.ok_or_else(|| Error::Failed(format!("{case} is not in the manifest")))?;
        let one = |name: &String| {
            let bytes = files.get(name);
            let bytes = bytes.ok_or_else(|| Error::Failed(format!("{case} was given no {name}")));
            Ok((name.clone(), plain::declared(bytes?)))
        };
        let files: Result<BTreeMap<String, String>, Error> = its.files.iter().map(one).collect();
        self.line(&Line::Begun(Begun {
            case: case.to_owned(),
            files: files?,
        }))
    }

    /// What was seen of the case `open`, which `end` ended. `states` are the copy's before it
    /// and after it.
    fn seen(
        &mut self,
        open: Open,
        end: &Ended,
        expected: Expected,
        within: [Timestamp; 2],
        states: [&State; 2],
    ) -> Result<Seen, Error> {
        let verdict = match end.status.as_str() {
            "passed" => Verdict::Pass,
            "failed" | "timedOut" => Verdict::Fail,
            _ => return failed(&format!("{} was {}", open.case, end.status)),
        };
        let mut unread = Vec::new();
        let mut commands = Vec::new();
        for one in &open.commands {
            commands.push(one.kept(&mut self.names, &mut unread));
        }
        // Words that are what a command said are not told again.
        let mut told = |text: &str| {
            let at = open.commands.iter().position(|one| one.is_in(text));
            if let Some(at) = at {
                return format!("(what command {} said)", at + 1);
            }
            let (text, is_changed) = self.names.clean(&effects::bare(text));
            if is_changed {
                unread.push("the words of an assertion or an error".to_owned());
            }
            text
        };
        let mut assertions = open.assertions;
        for one in &mut assertions {
            one.said = told(&one.said);
        }
        let errors = end.errors.iter().map(|one| told(one)).collect();
        let notes = end.notes.iter().map(|one| told(one)).collect();
        let [before, after] = states;
        let effects = before.against(after, &mut self.names, &mut unread);
        unread.sort();
        unread.dedup();
        Ok(Seen {
            case: open.case,
            within,
            verdict,
            status: end.status.clone(),
            ms: effects::whole(end.ms),
            expected,
            steps: open.steps,
            assertions,
            errors,
            notes,
            commands,
            effects,
            artifacts: Vec::new(),
            unread,
        })
    }

    /// Writes `seen` and the pictures among what the runner `left`, and that the case ended.
    fn kept(&mut self, copy: &Copy<'_>, mut seen: Seen, left: &[String]) -> Result<(), Error> {
        let name = seen.case.trim_end_matches(CASE).to_owned();
        let place = copy.folder.join("app/target/scenarios");
        // A picture shows a page, and no address or mail. All else is text, and is not kept.
        let is_picture = |path: &&Path| path.extension().is_some_and(|kind| kind == "png");
        let pictures = left.iter().map(Path::new).filter(is_picture);
        for (at, path) in pictures.enumerate() {
            let real = path.canonicalize().map_err(Error::io("read", path))?;
            if !real.starts_with(&place) {
                return failed("a picture is not the copy's");
            }
            let bytes = fs::read(&real).map_err(Error::io("read", &real))?;
            let file = self.bytes(&format!("cases/{name}-{}.png", at + 1), &bytes)?;
            seen.artifacts.push(file);
        }
        let text = serde_json::to_string_pretty(&seen)
            .map_err(|error| Error::Failed(format!("a case cannot be written: {error}")))?;
        let file = self.file(&format!("cases/{name}.json"), &format!("{text}\n"))?;
        let case = seen.case;
        self.line(&Line::Case(Named { case, file }))?;
        self.ended += 1;
        Ok(())
    }
}
