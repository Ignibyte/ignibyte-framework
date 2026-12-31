//! A set: the folder that holds one build and its copies.

use std::fs;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::json;

use crate::error::Error;
use crate::trial::fixture;
use crate::trial::fixture::Fixture;
use crate::trial::owned;
use crate::trial::owned::Journal;
use crate::trial::owned::Stage;
use crate::trial::record;
use crate::trial::text;

/// What the name of a set's folder begins with.
const NAMED: &str = "parity-trial.";

/// The folder, beside the sets, of what is known of each once it is gone.
const RECORDS: &str = "parity-trial-records";

/// The folders a set is in, under the checkout.
const BESIDE: [&str; 2] = ["var", "tmp"];

/// The folders a set has from its beginning.
const FOLDERS: [&str; 6] = ["base", "copies", "docker", "home", "logs", "tmp"];

/// The file of the SHA-256 of the program a set has built.
const BUILT: &str = "built";

/// What the logs of a set's build end in.
const LOG: &str = ".log";

/// What a set's own file says. Its removal needs the id alone; the others are due before
/// anything is done with it.
#[derive(Debug, Serialize, Deserialize)]
struct About {
    /// Its id.
    id: String,
    /// Its fixture.
    #[serde(default)]
    fixture: Value,
    /// The digest of the fixture's inputs.
    #[serde(default)]
    inputs: Value,
    /// The digest of the state the fixture gives.
    #[serde(default)]
    files: Value,
    /// The SHA-256 of the tool that began it.
    #[serde(default)]
    tool: Value,
}

/// A line of the private record beside the sets.
#[derive(Debug, Deserialize)]
struct Noted {
    /// The copy.
    copy: String,
    /// What was done.
    what: String,
    /// More of it.
    more: Value,
}

/// A set, held by this program alone until it is dropped.
#[derive(Debug)]
pub(super) struct Set {
    /// The checkout.
    pub(super) root: PathBuf,
    /// Its folder.
    pub(super) path: PathBuf,
    /// Its id.
    pub(super) id: String,
    /// What its copies start from.
    pub(super) fixture: Fixture,
    /// What its own file says.
    about: About,
    /// The user of the checkout.
    pub(super) owner: u32,
    /// Its lock, held while this is.
    _lock: File,
}

impl Set {
    /// Makes a new one in the checkout at `root`.
    pub(super) fn begin(root: &Path, fixture: &Fixture) -> Result<Self, Error> {
        let root = root.canonicalize().map_err(Error::io("read", root))?;
        let id = text::random_hex(4)?;
        let owner = fs::metadata(&root).map_err(Error::io("read", &root))?.uid();
        let beside = record::above(&root, &BESIDE, owner)?;
        let path = beside.join(format!("{NAMED}{id}"));
        record::folder(&path)?;
        for name in FOLDERS {
            record::folder(&path.join(name))?;
        }
        let records = beside.join(RECORDS);
        if records.symlink_metadata().is_err() {
            record::folder(&records)?;
        }
        record::held(&records, owner)?;
        let about = About {
            id,
            fixture: fixture.name.clone().into(),
            inputs: fixture.inputs().into(),
            files: fixture.digest().into(),
            tool: own_digest()?.into(),
        };
        let text = serde_json::to_string(&about)
            .map_err(|error| Error::Failed(format!("the set cannot be written: {error}")))?;
        record::file(&path.join("set.json"), text.as_bytes())?;
        record::file(&path.join("lock"), b"")?;
        Self::open(&root, &path)
    }

    /// Opens the one at `path`, which is ours by its place, its name and its own file.
    pub(super) fn open(root: &Path, path: &Path) -> Result<Self, Error> {
        let refused = |fact: &str| Error::Refused(fact.to_owned());
        let root = root.canonicalize().map_err(Error::io("read", root))?;
        let owner = fs::metadata(&root).map_err(Error::io("read", &root))?.uid();
        let named = path.file_name().and_then(|name| name.to_str());
        let id = named
            .and_then(|name| name.strip_prefix(NAMED))
            .filter(|id| owned::is_set(id))
            .ok_or_else(|| refused("folder: it has no set's name"))?;
        let beside = record::above(&root, &BESIDE, owner)?;
        if path.parent() != Some(beside.as_path()) {
            return Err(refused("folder: it is not in this checkout's var/tmp"));
        }
        record::held(path, owner)?;
        record::held(&path.join("copies"), owner)?;
        record::held(&path.join("logs"), owner)?;
        let about = record::text(&path.join("set.json"), owner)?;
        let about: Option<About> = serde_json::from_str(&about).ok();
        let about = about
            .filter(|about| about.id == id)
            .ok_or_else(|| refused("set"))?;
        // One of a fixture this tool has not is opened as the first one's, so that it can be
        // ended; `current` refuses all else.
        let fixture = fixture::NAMES
            .into_iter()
            .find(|name| about.fixture == *name);
        let fixture = Fixture::named(fixture.unwrap_or("trial-1"))?;
        let lock = record::open(&path.join("lock"), owner)?;
        lock.try_lock()
            .map_err(|_| refused("lock: another act is under way"))?;
        Ok(Self {
            fixture,
            root,
            path: path.to_path_buf(),
            id: id.to_owned(),
            about,
            owner,
            _lock: lock,
        })
    }

    /// Seals what the build left, so that no other program is run as the set's.
    pub(super) fn seal(&self) -> Result<(), Error> {
        let sum = digest_of(&self.program())?;
        record::file(&self.path.join(BUILT), sum.as_bytes())
    }

    /// Holds the set to be of this very tool, its fixture and the program that was built.
    /// All that runs the app or keeps a state asks it. What says what is there, and what
    /// removes it, does not: neither starts anything of the set's.
    pub(super) fn current(&self) -> Result<(), Error> {
        let stale = |what: &str| Err(Error::Refused(format!("stale: {what}; end the set")));
        if self.about.tool != own_digest()? {
            return stale("another build of this tool began the set");
        }
        if self.about.fixture != *self.fixture.name || self.about.files != self.fixture.digest() {
            return stale("the fixture is another");
        }
        if self.about.inputs != self.fixture.inputs() {
            return stale("its inputs are not the fixture's");
        }
        let altered = self.fixture.altered(&self.fixture.app(&self.root)?);
        if !altered.is_empty() {
            return stale(&format!("the inputs differ: {}", altered.join(", ")));
        }
        if record::text(&self.path.join(BUILT), self.owner)? != digest_of(&self.program())? {
            return stale("its program is not the one that was built");
        }
        Ok(())
    }

    /// The names of its copies, in order. Anything else among them is refused.
    pub(super) fn copies(&self) -> Result<Vec<String>, Error> {
        let folder = self.path.join("copies");
        let entries = fs::read_dir(&folder).map_err(Error::io("read", &folder))?;
        let mut names = Vec::new();
        for entry in entries {
            let name = entry.map_err(Error::io("read", &folder))?.file_name();
            let name = name.to_str().filter(|name| owned::is_copy(name));
            let name = name.ok_or_else(|| {
                Error::Refused("folder: something that is no copy is among them".to_owned())
            })?;
            names.push(name.to_owned());
        }
        names.sort();
        Ok(names)
    }

    /// The set's program with a clock.
    pub(super) fn program(&self) -> PathBuf {
        self.path.join("base/target/debug/parity-clock")
    }

    /// A new place in the set for what is not a copy yet, or no more.
    pub(super) fn aside(&self) -> Result<PathBuf, Error> {
        let folder = self.path.join("tmp");
        record::held(&folder, self.owner)?;
        Ok(folder.join(format!("aside-{}", text::random_hex(8)?)))
    }

    /// Whether a program of its build still runs: each holds its log.
    pub(super) fn is_building(&self) -> Result<bool, Error> {
        let held = record::held_logs(&self.path.join("logs"), LOG, self.owner)?;
        Ok(!held.is_empty())
    }

    /// What the private record says of `copy` since it was last begun.
    pub(super) fn journal(&self, copy: &str) -> Result<Option<Journal>, Error> {
        let path = self.records();
        if path.symlink_metadata().is_err() {
            return Ok(None);
        }
        let unread = || Error::Refused("private record: a line cannot be read".to_owned());
        let mut found: Option<Journal> = None;
        for line in record::text(&path, self.owner)?.lines() {
            let line: Noted = serde_json::from_str(line).map_err(|_| unread())?;
            if line.copy != copy {
                continue;
            }
            let word = |name: &str| line.more.get(name).and_then(Value::as_str);
            match (line.what.as_str(), &mut found) {
                ("intended", _) => {
                    found = Some(Journal {
                        label: word("label").ok_or_else(unread)?.to_owned(),
                        id: None,
                        stage: Stage::Intended,
                    });
                }
                ("created", Some(found)) => {
                    found.id = word("id").map(str::to_owned);
                    found.stage = Stage::Created;
                }
                ("stage", Some(found)) => {
                    let stage = line.more.get("stage").cloned().unwrap_or_default();
                    found.stage = serde_json::from_value(stage).map_err(|_| unread())?;
                }
                _ => {}
            }
        }
        Ok(found)
    }

    /// The file of the private record.
    fn records(&self) -> PathBuf {
        let folder = self.path.with_file_name(RECORDS);
        folder.join(format!("{}.jsonl", self.id))
    }

    /// Adds a line to what is known of the set once it is gone: `what` was done to `copy`,
    /// with `more`.
    pub(super) fn note(&self, copy: &str, what: &str, more: &Value) -> Result<(), Error> {
        let path = self.records();
        let at = Timestamp::now().to_string();
        let line = json!({ "at": at, "copy": copy, "what": what, "more": more });
        let mut file = record::log(&path, self.owner)?;
        writeln!(file, "{line}")
            .and_then(|()| file.sync_all())
            .map_err(Error::io("write", &path))
    }
}

/// The SHA-256 of the program that runs now, whatever stands at its path by now.
fn own_digest() -> Result<String, Error> {
    digest_of(Path::new("/proc/self/exe"))
}

/// The SHA-256 of the file at `path`. A program is large, so the system's own tool reads it.
fn digest_of(path: &Path) -> Result<String, Error> {
    let file = File::open(path).map_err(Error::io("open", path))?;
    let output = Command::new("/usr/bin/sha256sum")
        .env_clear()
        .stdin(file)
        .stderr(Stdio::null())
        .output()
        .map_err(Error::io("run", "/usr/bin/sha256sum"))?;
    let said = String::from_utf8_lossy(&output.stdout);
    let sum = said.split_whitespace().next().unwrap_or_default();
    if output.status.success() && sum.len() == 64 {
        Ok(sum.to_owned())
    } else {
        Err(Error::Failed("a program cannot be read".to_owned()))
    }
}
