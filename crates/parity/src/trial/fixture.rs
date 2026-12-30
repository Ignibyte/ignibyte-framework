//! What every copy starts from: the fixture, and the digest of all it stands on.

use std::collections::BTreeMap;
use std::path::Path;

use jiff::Timestamp;
use serde::Deserialize;

use crate::digest;
use crate::error::Error;
use crate::git::Places;

/// The name of the one fixture there is.
pub(super) const NAME: &str = "trial-1";

/// Its text.
const TOML: &str = include_str!("../../fixtures/trial-1/fixture.toml");

/// The state it gives, as [`crate::trial::snapshot`] writes it.
pub const START: &str = include_str!("../../fixtures/trial-1/start.json");

/// The digest of each input, as `sha256sum` gives it. It is no work of this tool's.
const INPUTS: &str = include_str!("../../fixtures/trial-1/inputs.sha256");

/// The program built beside the copied app.
pub(super) const PROGRAM: &str = include_str!("program.rs");

/// What gives node the copy's time.
pub(super) const DATE: &str = include_str!("date.cjs");

/// What starts an instance.
pub(super) const START_SH: &str = include_str!("start.sh");

/// The probe `clocks`.
pub(super) const CLOCKS: &str = include_str!("../../fixtures/trial-1/probes/clocks.spec.ts");

/// The probe `writes`.
pub(super) const WRITES: &str = include_str!("../../fixtures/trial-1/probes/writes.spec.ts");

/// The probe `looks`.
pub(super) const LOOKS: &str = include_str!("../../fixtures/trial-1/probes/looks.spec.ts");

/// The files of this crate the digest covers, by the names it gives them.
const OWN: [(&str, &str); 7] = [
    ("date.cjs", DATE),
    ("fixture.toml", TOML),
    ("probes/clocks.spec.ts", CLOCKS),
    ("probes/looks.spec.ts", LOOKS),
    ("probes/writes.spec.ts", WRITES),
    ("program.rs", PROGRAM),
    ("start.sh", START_SH),
];

/// The folder of the commit the copies are of.
const APP: &str = "trial/";

/// The folder of a round's config and helpers.
pub(super) const TESTS: &str = "tests/product";

/// How SQL and a migration ask the database for the time.
const SQL_TIMES: [&str; 6] = [
    "now()",
    "current_timestamp",
    "current_date",
    "current_time",
    "clock_timestamp",
    "use_current",
];

/// How Rust reads the host's clock.
const HOST_TIMES: [&str; 5] = [
    "Timestamp::now()",
    "SystemTime::now()",
    "Instant::now()",
    "Zoned::now()",
    "Utc::now()",
];

/// A fixture.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    /// Its name.
    pub name: String,
    /// The commit its copies are of.
    pub commit: String,
    /// The image of each instance, by its local id.
    pub image: String,
    /// The version of PostgreSQL there.
    pub postgres: String,
    /// What text is sorted by.
    pub locale: String,
    /// The copy's time at its start.
    pub start: Timestamp,
    /// The zone of the app, its commands and its database.
    pub zone: String,
    /// The zone of node and the browser in a round.
    pub browser_zone: String,
    /// The locks a build is made from.
    pub locks: Vec<String>,
    /// The commands of the app that may be run.
    pub commands: Vec<String>,
    /// Every migration, by path.
    pub migrations: Vec<String>,
    /// The files of `tests/product` a round stands on, by name.
    pub helpers: Vec<String>,
    /// Which columns name a file the app gave a random name.
    pub generated: Vec<Generated>,
    /// What may be told of the text of one mail.
    pub reminder: Reminder,
    /// The row that is given the copy's time.
    pub settle: Settle,
    /// Where the app reads the host's clock.
    pub host_time: Vec<HostTime>,
    /// Its users, in the order they are made.
    pub users: Vec<User>,
    /// Its seeds, in the order they are run.
    pub seeds: Vec<Seed>,
    /// What a snapshot does not show.
    pub masks: Vec<Mask>,
}

/// A column that names stored files, whose names are random.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generated {
    /// Its table.
    pub table: String,
    /// The column, a list.
    pub column: String,
    /// The key of an entry that is the file's name.
    pub key: String,
}

/// What of a mail's text may be told: words that are the fixture's own.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reminder {
    /// The subject of the mail.
    pub subject: String,
    /// The line that has the day, as `{day}`.
    pub day: String,
    /// What the title of each task the acts make begins with.
    pub titles: Vec<String>,
}

/// The one row whose times the database gives.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settle {
    /// Its table.
    pub table: String,
    /// The columns.
    pub columns: Vec<String>,
    /// The migration that asks for the time.
    pub source: String,
}

/// A place in the app that reads the host's clock.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostTime {
    /// The file.
    pub path: String,
    /// What it calls, once.
    pub call: String,
    /// Why no copy differs by it.
    pub why: String,
}

/// A user of the app.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct User {
    /// Their address.
    pub email: String,
    /// Their name.
    pub name: String,
    /// Their role, or none.
    pub role: Option<String>,
}

/// A seed of the app.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seed {
    /// Its name for `db:seed`.
    pub name: String,
    /// Its table.
    pub table: String,
    /// How many rows it makes.
    pub rows: usize,
    /// Its spec.
    pub spec: String,
    /// Its seeder.
    pub seeder: String,
}

/// What a mask still tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    /// How many rows the table has.
    Count,
    /// Whether the value is there.
    Present,
    /// Whether it has the form of a bcrypt hash.
    Bcrypt,
}

/// A value that differs from run to run.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    /// Its table.
    pub table: String,
    /// Its column, or `*` for the whole table.
    pub column: String,
    /// What is still told of it.
    pub checks: Checks,
    /// Why it differs.
    pub why: String,
}

/// Files by their paths.
pub type Files = BTreeMap<String, Vec<u8>>;

impl Fixture {
    /// The fixture `name`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when there is none of that name.
    pub fn named(name: &str) -> Result<Self, Error> {
        let fixture: Self = toml::from_str(TOML)
            .map_err(|error| Error::Failed(format!("the fixture cannot be read: {error}")))?;
        if fixture.name == name {
            Ok(fixture)
        } else {
            Err(Error::Refused(format!("fixture: there is no `{name}`")))
        }
    }

    /// The app's own files at the fixture's commit, out of the checkout at `root`.
    ///
    /// # Errors
    ///
    /// When the commit is not there.
    pub fn app(&self, root: &Path) -> Result<Files, Error> {
        let places = Places {
            root: root.to_path_buf(),
            folders: BTreeMap::new(),
        };
        let repository = places.repository("ignibyte", /* is_here */ true)?;
        let mut listed = repository.listed(&self.commit)?;
        listed.retain(|one| one.path.starts_with(APP) && !one.is_link());
        let objects: Vec<&str> = listed.iter().map(|one| one.object.as_str()).collect();
        let blobs = repository.blobs(&objects)?;
        let paths = listed.into_iter().map(|one| one.path);
        Ok(paths.zip(blobs).collect())
    }

    /// Every input the committed list and the bytes there are do not agree on: this crate's
    /// own files, and of `app` the migrations, the seeds and the locks.
    #[must_use]
    pub fn altered(&self, app: &Files) -> Vec<String> {
        let mut found: BTreeMap<&str, String> = OWN
            .iter()
            .map(|(name, text)| (*name, digest::of(text.as_bytes())))
            .collect();
        for path in self.sources() {
            if let Some(bytes) = app.get(path) {
                found.insert(path, digest::of(bytes));
            }
        }
        let listed: BTreeMap<&str, &str> = INPUTS
            .lines()
            .filter_map(|line| line.split_once("  "))
            .map(|(sum, path)| (path, sum))
            .collect();
        let mut names: Vec<&str> = listed.keys().chain(found.keys()).copied().collect();
        names.sort_unstable();
        names.dedup();
        let is_other =
            |name: &&str| found.get(name).map(String::as_str) != listed.get(name).copied();
        names
            .into_iter()
            .filter(is_other)
            .map(str::to_owned)
            .collect()
    }

    /// The config and the helpers of a round, by name, out of `app`.
    ///
    /// # Errors
    ///
    /// [`Error::Failed`] when `app` lacks one of them.
    pub fn helpers(&self, app: &Files) -> Result<Files, Error> {
        let one = |name: &String| {
            let bytes = app.get(&format!("{APP}{TESTS}/{name}")).cloned();
            let bytes = bytes.ok_or_else(|| Error::Failed(format!("the commit has no {name}")));
            Ok((name.clone(), bytes?))
        };
        self.helpers.iter().map(one).collect()
    }

    /// The files of the commit the digest covers.
    fn sources(&self) -> impl Iterator<Item = &String> {
        let seeds = self
            .seeds
            .iter()
            .flat_map(|seed| [&seed.spec, &seed.seeder]);
        self.migrations.iter().chain(&self.locks).chain(seeds)
    }

    /// Where `app` is not what the fixture says of it: a migration or a seed more or less,
    /// or a reading of a clock that is not the app's.
    #[must_use]
    pub fn faults(&self, app: &Files) -> Vec<String> {
        let mut faults = Vec::new();
        let is_migration = |path: &&String| {
            path.contains("/migrations/") && is_rust(path) && !path.ends_with("/mod.rs")
        };
        let migrations: Vec<&String> = app.keys().filter(is_migration).collect();
        if migrations != self.migrations.iter().collect::<Vec<_>>() {
            faults.push("its migrations are not the ones the fixture names".to_owned());
        }
        let seeds = app.keys().filter(|path| path.ends_with(".seed.toml"));
        if !seeds.eq(self.seeds.iter().map(|seed| &seed.spec)) {
            faults.push("its seeds are not the ones the fixture names".to_owned());
        }
        for (path, bytes) in app.iter().filter(|(path, _)| is_rust(path)) {
            let text = String::from_utf8_lossy(bytes);
            let code = text
                .lines()
                .map(str::trim_start)
                .filter(|line| !line.starts_with("//"));
            for line in code {
                faults.extend(self.clocks(path, line));
            }
        }
        for one in &self.host_time {
            let text = app
                .get(&one.path)
                .map(|bytes| String::from_utf8_lossy(bytes));
            let count = text.map_or(0, |text| text.matches(&one.call).count());
            if count != 1 {
                faults.push(format!("{} has `{}` {count} times", one.path, one.call));
            }
        }
        faults
    }

    /// The fault of one line of code that asks for the time where the fixture does not say so.
    fn clocks(&self, path: &str, line: &str) -> Option<String> {
        if path.contains("/migrations/") {
            let low = line.to_lowercase();
            let asked = SQL_TIMES.iter().any(|word| low.contains(word));
            return (asked && path != self.settle.source)
                .then(|| format!("{path} asks the database for the time"));
        }
        let asked = HOST_TIMES.iter().any(|call| line.contains(call));
        let is_told = |one: &HostTime| one.path == path && line.contains(&one.call);
        (asked && !self.host_time.iter().any(is_told))
            .then(|| format!("{path} reads the host's clock"))
    }
}

/// The digest of the fixture, which its results name: that of the state it gives, which
/// holds the digest of its inputs.
#[must_use]
pub fn digest() -> String {
    digest::of(START.as_bytes())
}

/// The digest of the fixture's inputs: that of the committed list of the digest of each.
#[must_use]
pub fn inputs() -> String {
    digest::of(INPUTS.as_bytes())
}

/// Whether the file at `path` is Rust.
fn is_rust(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|kind| kind == "rs")
}
