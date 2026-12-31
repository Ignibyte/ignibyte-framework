//! What every copy starts from: the fixture, and the digest of all it stands on.

use std::collections::BTreeMap;
use std::path::Path;

use jiff::Timestamp;
use serde::Deserialize;

use crate::digest;
use crate::error::Error;
use crate::git::Places;
use crate::trial::changed;
use crate::trial::changed::Changed;

/// What is one fixture's own, beside what its text says.
#[derive(Debug)]
struct Kept {
    /// Its name.
    name: &'static str,
    /// Its text.
    text: &'static str,
    /// The state it gives, as [`crate::trial::snapshot`] writes it.
    start: &'static str,
    /// The digest of each input, as `sha256sum` gives it. It is no work of this tool's.
    inputs: &'static str,
    /// The path of the manifest of the cases that run on it.
    manifest: &'static str,
    /// That manifest, whole, as this tool was built with it. It holds nothing of this crate's
    /// but the frozen commit's, so it can be built in.
    frozen: &'static str,
    /// The version of `laravel-rust` its app is of.
    laravel: &'static str,
}

/// The first one: the trial of the frozen archive.
const FIRST: Kept = Kept {
    name: "trial-1",
    text: include_str!("../../fixtures/trial-1/fixture.toml"),
    start: include_str!("../../fixtures/trial-1/start.json"),
    inputs: include_str!("../../fixtures/trial-1/inputs.sha256"),
    manifest: "crates/parity/golden/rust-6722175.json",
    frozen: include_str!("../../golden/rust-6722175.json"),
    laravel: "0.5.0",
};

/// The second: the same trial, moved to Laravel Rust 0.7.0. The texts of this crate that both
/// use are the first one's, and stay as they are.
const SECOND: Kept = Kept {
    name: "trial-2",
    text: include_str!("../../fixtures/trial-2/fixture.toml"),
    start: include_str!("../../fixtures/trial-2/start.json"),
    inputs: include_str!("../../fixtures/trial-2/inputs.sha256"),
    manifest: "crates/parity/golden/rust-trial-2.json",
    frozen: include_str!("../../golden/rust-trial-2.json"),
    laravel: "0.7.0",
};

/// The names of the fixtures there are.
pub(super) const NAMES: [&str; 2] = [FIRST.name, SECOND.name];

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

/// The files of this crate each fixture's digest covers, by the names it gives them. Its own
/// text is one more.
const OWN: [(&str, &str); 6] = [
    ("date.cjs", DATE),
    ("probes/clocks.spec.ts", CLOCKS),
    ("probes/looks.spec.ts", LOOKS),
    ("probes/writes.spec.ts", WRITES),
    ("program.rs", PROGRAM),
    ("start.sh", START_SH),
];

/// The folder of the app in the repository.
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
    /// The files laid over the commit, which are not its own.
    #[serde(default)]
    pub changed: Vec<Changed>,
    /// What is kept beside its text.
    #[serde(skip, default = "first")]
    kept: &'static Kept,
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
        let Some(kept) = [&FIRST, &SECOND].into_iter().find(|one| one.name == name) else {
            return Err(Error::Refused(format!("fixture: there is no `{name}`")));
        };
        let fixture: Self = toml::from_str(kept.text)
            .map_err(|error| Error::Failed(format!("the fixture cannot be read: {error}")))?;
        if fixture.name == name {
            Ok(Self { kept, ..fixture })
        } else {
            Err(Error::Failed(format!("the text of `{name}` is another's")))
        }
    }

    /// The state it gives, as it is committed.
    #[must_use]
    pub fn start_state(&self) -> &'static str {
        self.kept.start
    }

    /// Its digest, which its results name: that of the state it gives, which holds the digest
    /// of its inputs.
    #[must_use]
    pub fn digest(&self) -> String {
        digest::of(self.kept.start.as_bytes())
    }

    /// The digest of its inputs: that of the committed list of the digest of each.
    #[must_use]
    pub fn inputs(&self) -> String {
        digest::of(self.kept.inputs.as_bytes())
    }

    /// The path of the manifest of the cases that run on it.
    #[must_use]
    pub fn manifest(&self) -> &'static str {
        self.kept.manifest
    }

    /// Whether `sum` is the SHA-256 of that very manifest. One with the same names and other
    /// bytes agrees with itself, and is of another build.
    #[must_use]
    pub fn is_its_manifest(&self, sum: &str) -> bool {
        digest::of(self.kept.frozen.as_bytes()) == sum
    }

    /// The version of `laravel-rust` its app is of.
    #[must_use]
    pub fn laravel(&self) -> &'static str {
        self.kept.laravel
    }

    /// The app's own files: those of the fixture's commit, out of the checkout at `root`, with
    /// the ones it lays over them.
    ///
    /// # Errors
    ///
    /// When the commit is not there, and [`Error::Refused`] for a file it lays over that is
    /// not as it is named.
    pub fn app(&self, root: &Path) -> Result<Files, Error> {
        let places = Places {
            root: root.to_path_buf(),
            folders: BTreeMap::new(),
        };
        let repository = places.repository("ignibyte", /* is_here */ true)?;
        let mut listed = repository.listed(&self.commit)?;
        let laid = changed::read(&self.changed, root, &repository, &listed)?;
        listed.retain(|one| one.path.starts_with(APP) && !one.is_link());
        let objects: Vec<&str> = listed.iter().map(|one| one.object.as_str()).collect();
        let blobs = repository.blobs(&objects)?;
        let paths = listed.into_iter().map(|one| one.path);
        let mut files: Files = paths.zip(blobs).collect();
        files.extend(laid.into_iter().filter(|(path, _)| path.starts_with(APP)));
        Ok(files)
    }

    /// The files it lays over its commit, by path.
    ///
    /// # Errors
    ///
    /// As [`Self::app`].
    pub fn laid(&self, root: &Path) -> Result<Files, Error> {
        let places = Places {
            root: root.to_path_buf(),
            folders: BTreeMap::new(),
        };
        let repository = places.repository("ignibyte", /* is_here */ true)?;
        let listed = repository.listed(&self.commit)?;
        changed::read(&self.changed, root, &repository, &listed)
    }

    /// Every input the committed list and the bytes there are do not agree on: this crate's
    /// own files, and of `app` the migrations, the seeds, the locks and what is laid over it.
    #[must_use]
    pub fn altered(&self, app: &Files) -> Vec<String> {
        let mut found: BTreeMap<&str, String> = OWN
            .iter()
            .chain([&("fixture.toml", self.kept.text)])
            .map(|(name, text)| (*name, digest::of(text.as_bytes())))
            .collect();
        for path in self.sources() {
            if let Some(bytes) = app.get(path) {
                found.insert(path, digest::of(bytes));
            }
        }
        let listed: BTreeMap<&str, &str> = self
            .kept
            .inputs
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
        let laid = self.changed.iter().map(|one| &one.path);
        let laid = laid.filter(|path| path.starts_with(APP) && !self.locks.contains(path));
        self.migrations
            .iter()
            .chain(&self.locks)
            .chain(seeds)
            .chain(laid)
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

/// What is kept of a fixture whose text alone was read: the first one's.
fn first() -> &'static Kept {
    &FIRST
}

/// Whether the file at `path` is Rust.
fn is_rust(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|kind| kind == "rs")
}
