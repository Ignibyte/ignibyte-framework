//! A round: one browser probe of the fixture's own, run on a copy.
//!
//! A probe is named by its id, and no path is ever taken. The round's folder holds the
//! frozen config and helpers and that one spec, so there is no other to be found.

use std::fs;
use std::iter;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;
use std::time::Instant;

use jiff::Timestamp;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::trial::copy;
use crate::trial::copy::Copy;
use crate::trial::fixture;
use crate::trial::fixture::Files;
use crate::trial::owned::Act;
use crate::trial::owned::Clock;
use crate::trial::owned::Start;
use crate::trial::process;
use crate::trial::process::Settings;
use crate::trial::record;

/// How long a round has.
const ROUND: Duration = Duration::from_secs(120);

/// How often its processes are looked for.
const LOOK: Duration = Duration::from_millis(100);

/// What a probe's one line begins with.
const TOLD: &str = "PARITY ";

/// The longest an act or a question may take for its time to be known, in milliseconds.
const CLOSE: i64 = 2_000;

/// How far a time may be outside the host's around it, in milliseconds: node reckons the
/// host's time from its own start.
const SLACK: i64 = 250;

/// The zone the server and a command say they are in, and a process each starts.
const UTC: &str = "UTC UTC+0000";

/// The fault of a bracket too long to say when what is in it was.
const LONG: &str = "an act or a question took more than two seconds";

/// The fault of a page that asked another address than the app's.
const ELSEWHERE: &str = "a request went elsewhere";

/// What `travel` moves the server by in the probe `clocks`, in milliseconds.
const MOVED: i64 = 120_000;

/// The hour in Chicago at noon in UTC on the fixture's day, in summer time.
const HOUR: i64 = 7;

/// A browser probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// Which time and zone each reader has.
    Clocks,
    /// The same, with node left on the host's time: it must be found.
    ClocksNodeLeft,
    /// Leaves a user and a note.
    Writes,
    /// Says whether they are there.
    Looks,
}

/// Playwright's report, of a list or of a run.
#[derive(Debug, Deserialize)]
pub struct Report {
    /// Its config.
    config: Config,
    /// The files it found.
    suites: Vec<Suite>,
    /// What went wrong outside of a test.
    #[serde(default)]
    errors: Vec<Fault>,
}

/// The part of the config that is read.
#[derive(Debug, Deserialize)]
struct Config {
    /// Its projects.
    projects: Vec<serde_json::Value>,
}

/// A file of tests, or a group in one.
#[derive(Debug, Deserialize)]
struct Suite {
    /// The file.
    file: String,
    /// Its groups.
    #[serde(default)]
    suites: Vec<Suite>,
    /// Its tests.
    #[serde(default)]
    specs: Vec<Spec>,
}

/// A test, by its title.
#[derive(Debug, Deserialize)]
struct Spec {
    /// Its title.
    title: String,
    /// It, once for each project.
    tests: Vec<Test>,
}

/// A test of a project.
#[derive(Debug, Deserialize)]
struct Test {
    /// Each time it was run.
    #[serde(default)]
    results: Vec<Attempt>,
}

/// One run of a test.
#[derive(Debug, Deserialize)]
struct Attempt {
    /// How it went.
    status: String,
    /// Which one it is, from 0.
    #[serde(default)]
    retry: u32,
    /// What it printed.
    #[serde(default)]
    stdout: Vec<Printed>,
    /// What went wrong.
    #[serde(default)]
    errors: Vec<Fault>,
}

/// A piece of what was printed.
#[derive(Debug, Deserialize)]
struct Printed {
    /// The text.
    #[serde(default)]
    text: String,
}

/// A fault.
#[derive(Debug, Deserialize)]
struct Fault {
    /// Its words.
    #[serde(default)]
    message: String,
}

/// What a round showed.
#[derive(Debug)]
pub(super) struct Told {
    /// The probe's one line.
    pub(super) said: String,
    /// What did not hold, or nothing.
    pub(super) faults: Vec<String>,
}

/// What the probes `writes` and `looks` print, as far as it is judged.
#[derive(Debug, Deserialize)]
struct Asked {
    /// How many requests went to another address than the app's, and were stopped.
    elsewhere: u32,
}

/// What the probe `clocks` prints. Each time of the host's is by the clock of node that no
/// script moves, in milliseconds.
#[derive(Debug, Deserialize)]
struct Clocks {
    /// The host's time around the making of each row: a user by a command, then two notes by
    /// the server.
    made: [Around; 3],
    node: Timed<Reader>,
    browser: Timed<Reader>,
    /// The server's zone, and that of a process it starts.
    zone: String,
    before: Both,
    /// The host's time around `travel`.
    travel: Around,
    moved: Both,
    later: Timed<Timestamp>,
    back: Timed<Timestamp>,
    runs: Timed<Timestamp>,
    elsewhere: u32,
}

/// The host's time just before something and just after it, in milliseconds.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Around(i64, i64);

/// What was given, and the host's time around it.
#[derive(Debug, Deserialize)]
struct Timed<T> {
    at: Around,
    is: T,
}

/// The time and the zone of node or the browser.
#[derive(Debug, Deserialize)]
struct Reader {
    /// Its time, in milliseconds.
    now: i64,
    /// `new Date()`, of node alone.
    made: Option<i64>,
    /// Its zone.
    zone: String,
    /// The hour it gives noon in UTC on the fixture's day.
    hour: i64,
}

/// The time of the server and of a command.
#[derive(Debug, Deserialize)]
struct Both {
    server: Timed<Timestamp>,
    command: Timed<About>,
}

/// What a command says of its clock.
#[derive(Debug, Deserialize)]
struct About {
    now: Timestamp,
    zone: String,
}

/// What the database says once the probe `clocks` has ended.
#[derive(Debug, Deserialize)]
pub struct Rows {
    /// The host's time before it was asked and after, in milliseconds.
    asked: (i64, i64),
    /// Its own time, in milliseconds.
    database: i64,
    /// When each of the probe's rows says it was made, in microseconds, in the order they
    /// were made in.
    made: [i64; 3],
}

impl Probe {
    /// The probe whose id is `id`, one of four.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] for anything else: a case of the trial's, a path, or two ids.
    pub fn named(id: &str) -> Result<Self, Error> {
        match id {
            "clocks" => Ok(Self::Clocks),
            "clocks-node-left" => Ok(Self::ClocksNodeLeft),
            "writes" => Ok(Self::Writes),
            "looks" => Ok(Self::Looks),
            _ => Err(Error::Refused(
                "probe: it is none of clocks, clocks-node-left, writes and looks".to_owned(),
            )),
        }
    }

    /// Its test's title and its spec.
    fn spec(self) -> (&'static str, &'static str) {
        match self {
            Self::Clocks | Self::ClocksNodeLeft => ("clocks", fixture::CLOCKS),
            Self::Writes => ("writes", fixture::WRITES),
            Self::Looks => ("looks", fixture::LOOKS),
        }
    }
}

impl Report {
    /// The report `text`, which must name `title`'s file, one project and its one test,
    /// and nothing else.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when it cannot be read or names anything else.
    pub fn read(text: &str, title: &str) -> Result<Self, Error> {
        let report: Self = serde_json::from_str(text)
            .map_err(|_| Error::Refused("probe: its report cannot be read".to_owned()))?;
        let refused = |what: &str| Err(Error::Refused(format!("probe: the runner found {what}")));
        if report.config.projects.len() != 1 {
            return refused("another number of projects than one");
        }
        let [suite] = report.suites.as_slice() else {
            return refused("another number of files than one");
        };
        let ([], [spec]) = (suite.suites.as_slice(), suite.specs.as_slice()) else {
            return refused("another number of tests than one");
        };
        if suite.file != format!("{title}.spec.ts") || spec.title != title || spec.tests.len() != 1
        {
            return refused("another test than the probe's");
        }
        Ok(report)
    }

    /// Holds the report `text` to be of a list that ran nothing and met no fault, and names
    /// `title`'s test alone.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when it is not.
    pub fn listed(text: &str, title: &str) -> Result<(), Error> {
        let report = Self::read(text, title)?;
        let is_run = !report.attempts().is_empty();
        if is_run || !report.errors.is_empty() {
            let what = if is_run { "a run" } else { "a fault" };
            return Err(Error::Refused(format!("probe: its list has {what}")));
        }
        Ok(())
    }

    /// Every run of its one test.
    fn attempts(&self) -> &[Attempt] {
        let spec = self.suites.first().and_then(|suite| suite.specs.first());
        let test = spec.and_then(|spec| spec.tests.first());
        test.map_or(&[], |test| test.results.as_slice())
    }

    /// What keeps it from being one run that passed, or nothing.
    #[must_use]
    pub fn faults(&self) -> Vec<String> {
        let attempts = self.attempts();
        let is_one = matches!(attempts, [one] if one.status == "passed" && one.retry == 0);
        let its = attempts.iter().flat_map(|one| &one.errors);
        let words: Vec<&Fault> = self.errors.iter().chain(its).collect();
        if is_one && words.is_empty() {
            return Vec::new();
        }
        let first = "the probe did not run once and pass".to_owned();
        let words = words
            .into_iter()
            .filter_map(|one| one.message.lines().next().map(str::to_owned));
        iter::once(first).chain(words).collect()
    }

    /// The probe's one line, or nothing.
    fn told(&self) -> String {
        let printed: String = self
            .attempts()
            .iter()
            .flat_map(|one| &one.stdout)
            .map(|one| one.text.as_str())
            .collect();
        let said = printed.lines().find_map(|line| line.strip_prefix(TOLD));
        said.unwrap_or_default().to_owned()
    }
}

/// The first name that is in one of the two alone or has other bytes in each, or none.
#[must_use]
pub fn unlike<'one>(one: &'one Files, two: &'one Files) -> Option<&'one str> {
    let mut names = one.keys().chain(two.keys());
    let found = names.find(|name| one.get(*name) != two.get(*name));
    found.map(String::as_str)
}

/// Runs `probe` on `copy`, which must be migrated alone and have a clock that runs.
pub(super) fn run(copy: &Copy<'_>, probe: Probe) -> Result<Told, Error> {
    // Whose it is comes first, whatever it is fit for.
    copy.owned(Act::Write)?;
    let record = copy.record()?;
    let Clock::Behind(distance) = record.clock else {
        return Err(Error::Refused(
            "clock: a round needs one that runs".to_owned(),
        ));
    };
    if record.start != Start::Migrated {
        return Err(Error::Refused(
            "start: a round needs a copy that is migrated alone".to_owned(),
        ));
    }
    let (title, spec) = probe.spec();
    let app = copy.folder.join("app");
    let base = copy.set.path.join("base/trial");
    let mut files = helpers(copy, &base)?;
    files.insert(format!("{title}.spec.ts"), spec.as_bytes().to_vec());
    set_out(&base, &app, &files)?;
    let behind = (probe != Probe::ClocksNodeLeft).then_some(distance);
    let settings = settings(copy, behind)?;
    let list = playwright(copy, &base, &settings, "list", &["--list"])?;
    Report::listed(&list.text, title)?;
    if !list.is_done {
        return Err(Error::Refused(
            "probe: its list did not end well".to_owned(),
        ));
    }
    let began = Timestamp::now().as_millisecond();
    let ran = playwright(copy, &base, &settings, "run", &[])?;
    let ended = Timestamp::now().as_millisecond();
    let report = Report::read(&ran.text, title)?;
    let mut faults = report.faults();
    if !ran.is_done && faults.is_empty() {
        faults.push("the runner did not end well".to_owned());
    }
    let said = report.told();
    if faults.is_empty() {
        faults = match probe {
            Probe::Clocks | Probe::ClocksNodeLeft => {
                judged(&said, distance, (began, ended), &rows(copy)?)?
            }
            Probe::Writes | Probe::Looks => {
                let asked: Asked = line(&said)?;
                held(&[(ELSEWHERE, asked.elsewhere == 0)])
            }
        };
    }
    Ok(Told { said, faults })
}

/// The frozen config and helpers, from the commit's own objects. The build has the same, and
/// no other beside its cases, or nothing is run.
pub(super) fn helpers(copy: &Copy<'_>, base: &Path) -> Result<Files, Error> {
    let fixture = &copy.set.fixture;
    let theirs = fixture.helpers(&fixture.app(&copy.set.root)?)?;
    let from = base.join(fixture::TESTS);
    let mut found = Files::new();
    for entry in fs::read_dir(&from).map_err(Error::io("read", &from))? {
        let path = entry.map_err(Error::io("read", &from))?.path();
        if path.extension().is_some_and(|kind| kind == "ts") {
            let name = path.file_name().unwrap_or_default().display().to_string();
            let bytes = fs::read(&path).map_err(Error::io("read", &path))?;
            found.insert(name, bytes);
        }
    }
    match unlike(&theirs, &found) {
        Some(name) => Err(Error::Refused(format!(
            "helpers: the build's {name} is not the commit's"
        ))),
        None => Ok(theirs),
    }
}

/// Sets out `files`, by their names there, as the app's own folder of tests.
pub(super) fn set_out(base: &Path, app: &Path, files: &Files) -> Result<(), Error> {
    let tests = app.join("tests");
    if tests.symlink_metadata().is_ok() {
        fs::remove_dir_all(&tests).map_err(Error::io("remove", &tests))?;
    }
    let into = app.join(fixture::TESTS);
    record::folder(&tests)?;
    record::folder(&into)?;
    for (name, bytes) in files {
        let path = into.join(name);
        if let Some(folder) = path.parent().filter(|folder| !folder.is_dir()) {
            record::folder(folder)?;
        }
        record::file(&path, bytes)?;
    }
    let modules = app.join("node_modules");
    if modules.symlink_metadata().is_err() {
        symlink(base.join("node_modules"), &modules).map_err(Error::io("link", &modules))?;
    }
    Ok(())
}

/// The environment of the runner, which the server and the commands take over from it. Node is
/// `behind` the host by so many milliseconds, or has its time.
pub(super) fn settings(copy: &Copy<'_>, behind: Option<i64>) -> Result<Settings, Error> {
    let port = copy::free_port()?;
    let mut settings = copy.settings(&copy.set.fixture.browser_zone)?;
    let text = |path: PathBuf| path.display().to_string();
    // A socket left by a server that was killed would keep the next from opening its own.
    let clock = copy.folder.join("tmp/clock.sock");
    if clock.symlink_metadata().is_ok() {
        fs::remove_file(&clock).map_err(Error::io("remove", &clock))?;
    }
    let mut own = vec![
        ("SCENARIO_BINARY", text(copy.set.program())),
        ("SCENARIO_ADDRESS", format!("127.0.0.1:{port}")),
        ("SCENARIO_CLOCK", text(clock)),
        ("SCENARIO_KEY", copy.secret("key")?),
        ("FILESYSTEM_DISK", "scenarios".to_owned()),
        ("PLAYWRIGHT_BROWSERS_PATH", text(copy::browsers()?)),
    ];
    if let Some(distance) = behind {
        let date = copy.folder.join("init/date.cjs");
        record::file(&date, fixture::DATE.as_bytes())?;
        own.push(("PARITY_BEHIND_MS", distance.to_string()));
        own.push(("NODE_OPTIONS", format!("--require={}", text(date))));
    }
    settings.extend(
        own.into_iter()
            .map(|(name, value)| (name.to_owned(), value)),
    );
    Ok(settings)
}

/// What a run of the runner left.
struct Left {
    /// Whether it ended well.
    is_done: bool,
    /// Its report.
    text: String,
}

/// A call of Playwright with the frozen config, which tells what it does to `reporter`.
pub(super) fn runner(
    copy: &Copy<'_>,
    base: &Path,
    settings: &Settings,
    reporter: &str,
) -> Result<Command, Error> {
    let runner = base.join("node_modules/@playwright/test/cli.js");
    let runner = runner.canonicalize().map_err(Error::io("read", &runner))?;
    let node = Path::new(copy::NODE);
    let mut command = process::command(node, settings, &copy.folder.join("app"));
    command
        .arg(runner)
        .args(["test", "--config=tests/product/playwright.config.ts"])
        .arg(format!("--reporter={reporter}"))
        .stderr(Stdio::null());
    Ok(command)
}

/// Runs Playwright with `more`, and gives its report.
fn playwright(
    copy: &Copy<'_>,
    base: &Path,
    settings: &Settings,
    name: &str,
    more: &[&str],
) -> Result<Left, Error> {
    let logs = copy.folder.join("logs");
    let report = logs.join(format!("{name}.json"));
    if report.exists() {
        fs::remove_file(&report).map_err(Error::io("remove", &report))?;
    }
    let mut settings = settings.clone();
    settings.insert(
        "PLAYWRIGHT_JSON_OUTPUT_FILE".to_owned(),
        report.display().to_string(),
    );
    let mut command = runner(copy, base, &settings, "json")?;
    command.args(more);
    copy.owned(Act::Write)?;
    let mut child = copy.spawned(command, &copy.new_log(name)?)?;
    let end = Instant::now() + ROUND;
    let mut status = None;
    while status.is_none() && Instant::now() < end {
        // The server and the browser are the runner's, and are recorded as they come.
        copy.known()?;
        status = process::ended(&mut child, LOOK)?;
    }
    copy.halt(&mut child)?;
    let status = status.ok_or_else(|| Error::Failed("the runner did not end".to_owned()))?;
    let text = fs::read_to_string(&report)
        .map_err(|_| Error::Failed("the runner left no report".to_owned()))?;
    Ok(Left {
        is_done: status.success(),
        text,
    })
}

/// A probe's line, read.
fn line<T: DeserializeOwned>(said: &str) -> Result<T, Error> {
    serde_json::from_str(said)
        .map_err(|_| Error::Failed("the probe's line cannot be read".to_owned()))
}

impl Around {
    /// Whether `time` of the host's is in it, give or take [`SLACK`].
    fn has(self, time: i64) -> bool {
        (self.0 - SLACK..=self.1 + SLACK).contains(&time)
    }

    /// Whether it is short enough to say when something was.
    fn is_close(self) -> bool {
        (0..=CLOSE).contains(&(self.1 - self.0))
    }
}

/// What of the line `said` of the probe `clocks`, and of the `rows` it left, is not as it must
/// be on a copy `distance` milliseconds behind the host. `round` is the host's time before
/// the run and after it.
///
/// Each time is held to the host's own just before and just after it was made or asked, so
/// that how long the probe takes is no part of it.
///
/// # Errors
///
/// [`Error::Failed`] when the line cannot be read.
pub fn judged(
    said: &str,
    distance: i64,
    round: (i64, i64),
    rows: &Rows,
) -> Result<Vec<String>, Error> {
    let found: Clocks = line(said)?;
    let Clocks {
        made: [user, first, second],
        node,
        browser,
        before,
        moved,
        later,
        back,
        runs,
        ..
    } = &found;
    let server = |one: &Timed<Timestamp>| one.at.has(one.is.as_millisecond() + distance);
    let command = |one: &Timed<About>| one.at.has(one.is.now.as_millisecond() + distance);
    let there = |one: &Reader| one.zone == "America/Chicago" && one.hour == HOUR;
    let all = [
        *user,
        *first,
        *second,
        node.at,
        browser.at,
        before.server.at,
        before.command.at,
        found.travel,
        moved.server.at,
        moved.command.at,
        later.at,
        back.at,
        runs.at,
    ];
    let whole = Around(round.0, round.1);
    let made = node.is.made.unwrap_or_default();
    let is_node = whole.has(user.0) && whole.has(runs.at.1);
    let is_page = browser.at.has(browser.is.now);
    let is_early = found
        .travel
        .has(moved.server.is.as_millisecond() - MOVED + distance);
    let is_there = there(&node.is);
    let mut faults = held(&[
        (LONG, all.iter().all(|one| one.is_close())),
        ("node's unmoved clock is not the host's", is_node),
        (
            "node's date is not the copy's",
            node.at.has(node.is.now + distance),
        ),
        (
            "node's new date is not its date",
            made.abs_diff(node.is.now) <= SLACK.unsigned_abs(),
        ),
        ("node is not in Chicago", is_there),
        ("the page is not in Chicago", there(&browser.is)),
        ("the page's date is not the host's", is_page),
        (
            "the server's time is not the copy's",
            server(&before.server),
        ),
        (
            "a command's time is not the copy's",
            command(&before.command),
        ),
        (
            "the server or what it starts is not in UTC",
            found.zone == UTC,
        ),
        (
            "a command or what it starts is not in UTC",
            before.command.is.zone == UTC && moved.command.is.zone == UTC,
        ),
        ("travel did not move the server two minutes", is_early),
        ("travel moved a command", command(&moved.command)),
        (
            "the server did not stand still",
            later.is == moved.server.is,
        ),
        ("travelBack did not bring the server back", server(back)),
        (
            "the server does not run again",
            runs.is > back.is && server(runs),
        ),
        (ELSEWHERE, found.elsewhere == 0),
    ]);
    faults.extend(left(&found.made, distance, rows));
    Ok(faults)
}

/// What of the `rows` made in the times `around` them is not as it must be.
fn left(around: &[Around; 3], distance: i64, rows: &Rows) -> Vec<String> {
    let [user, first, second] = around;
    let [by_command, one, two] = rows.made;
    let row = |at: &Around, time: i64| at.has(time.div_euclid(1000) + distance);
    let asked = Around(rows.asked.0, rows.asked.1);
    held(&[
        (
            "a command's row is not of the copy's time",
            row(user, by_command),
        ),
        (
            "the server's rows are not of the copy's time",
            row(first, one) && row(second, two),
        ),
        (
            "two rows made one after another are not in order",
            by_command < one && one < two,
        ),
        (
            "the database's time is not the host's",
            asked.is_close() && asked.has(rows.database),
        ),
    ])
}

/// The rows the probe `clocks` left, and the database's own time.
fn rows(copy: &Copy<'_>) -> Result<Rows, Error> {
    let before = Timestamp::now().as_millisecond();
    let said = copy.ask(
        "SELECT (extract(epoch FROM now()) * 1000)::bigint;
         SELECT (extract(epoch FROM created_at) * 1000000)::bigint FROM users WHERE name = 'Probe';
         SELECT (extract(epoch FROM created_at) * 1000000)::bigint FROM notes
           WHERE title IN ('Parity first', 'Parity second') ORDER BY title;",
    )?;
    let after = Timestamp::now().as_millisecond();
    let times: Result<Vec<i64>, _> = said.lines().map(str::parse).collect();
    let times = times.map_err(|_| Error::Failed("the rows cannot be read".to_owned()))?;
    let [database, made @ ..] = times.as_slice() else {
        return Err(Error::Failed("the database told no time".to_owned()));
    };
    let made = made
        .try_into()
        .map_err(|_| Error::Failed("the probe did not leave its three rows".to_owned()))?;
    Ok(Rows {
        asked: (before, after),
        database: *database,
        made,
    })
}

/// The words of each that does not hold.
fn held(all: &[(&str, bool)]) -> Vec<String> {
    all.iter()
        .filter(|(_, holds)| !holds)
        .map(|(words, _)| (*words).to_owned())
        .collect()
}
