//! `operations/`: a line on the disk for each request that may write, before anything is started,
//! so that one whose answer was lost is known and is not done twice. Each file is new and whole.
//! None is changed or deleted.

pub(crate) mod core;

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::fs::File;
use std::fs::TryLockError;
use std::io::ErrorKind;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::parent_id;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::time::SystemTime;

use ignibyte_adapter::own_files;
use ignibyte_pair::files;
use ignibyte_pair::files::There;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::is_hex;
use ignibyte_project::sha256;
use ignibyte_project::within;
use rustix::io::FdFlags;
use rustix::io::fcntl_setfd;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Map;
use serde_json::Value;

use self::core::Beside;
use self::core::Ended;
use self::core::Kept;
use self::core::Next;
use self::core::Outcome;
use self::core::Programs;
use self::core::Said;
use self::core::Stage;
use crate::fault::Fault;
use crate::fault::Word;
use crate::fault::usage;
use crate::home::Home;

/// The folder, in an installation.
const FOLDER: &str = "operations";

/// The mode of the folder: what a program said may be in it.
const PRIVATE: u32 = 0o700;

/// The mode of a file in it.
const MODE: u32 = 0o400;

/// The schema of each file.
const SCHEMA: &str = "ignibyte.operation/1";

/// The most bytes of a file.
const MOST: u64 = 512 * 1024 * 1024;

/// The longest id.
const LONGEST: usize = 128;

/// How many digits a file's name begins with.
const DIGEST: usize = 64;

/// The files of a request, by the end of their names.
const BEGUN: &str = "begun";
const STARTED: &str = "started";
const TAKEN: &str = "taken";
const ANSWERED: &str = "answered";
const SETTLED: &str = "settled";

/// Who settled a request.
pub(crate) const BY_ANSWER: &str = "answer";
pub(crate) const BY_LOOK: &str = "seen";
pub(crate) const BY_PERSON: &str = "person";

/// Where a project says its id, from its folder, and the most bytes of that file.
const PROJECT: &str = ".ignibyte/project.json";
const RECORD: u64 = 64 * 1024;

/// The system's random bytes.
const RANDOM: &str = "/dev/urandom";

/// What began.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Begun {
    /// `ignibyte.operation/1`.
    pub(crate) schema: String,
    /// The request's id.
    pub(crate) id: String,
    /// What was asked for: an operation, or `pass` for a word handed to the release.
    pub(crate) operation: String,
    /// The project's folder, or the one a new project was to have.
    pub(crate) root: PathBuf,
    /// The project's id. `null` for a new one.
    pub(crate) project: Option<String>,
    /// The engine that was to do it.
    pub(crate) engine: String,
    /// The commit of its release.
    pub(crate) release: String,
    /// The SHA-256 of that release's document.
    pub(crate) document: String,
    /// The SHA-256 of what was asked for, without the id.
    pub(crate) inputs: String,
    /// Who asked, by their own word. Nothing is chosen by it.
    pub(crate) asked_by: Option<String>,
    /// What each of the project's own files was. `null` when they could not be read.
    pub(crate) files: Option<BTreeMap<String, String>>,
    /// When, in seconds from 1970.
    pub(crate) at: u64,
}

/// That a program was about to be started.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    schema: String,
    at: u64,
}

/// That the program that was started took the request.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Taken {
    schema: String,
    /// The process that did.
    by: u32,
    at: u64,
}

/// What the program that was asked said.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answered {
    /// `ignibyte.operation/1`.
    pub(crate) schema: String,
    /// Its answer as it came, whole or not.
    pub(crate) text: String,
    /// Why this command refused it or had none: a word, what it says, and the exit.
    pub(crate) word: Option<String>,
    /// What it says.
    pub(crate) says: Option<String>,
    /// The code to end with.
    pub(crate) exit: u8,
    /// The id of the project that it tells of.
    pub(crate) project: Option<String>,
    /// `done`, `not-done`, `failed` or `uncertain`.
    pub(crate) outcome: String,
    /// When.
    pub(crate) at: u64,
}

/// What is so of it, for good.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settled {
    /// `ignibyte.operation/1`.
    pub(crate) schema: String,
    /// `done`, `not-done` or `failed`.
    pub(crate) outcome: String,
    /// `answer`, `seen` or `person`.
    pub(crate) by: String,
    /// Why, as the person said it.
    pub(crate) because: Option<String>,
    /// The id of the project it was of, or that a new one got.
    pub(crate) project: Option<String>,
    /// The project's own files that were not as before when it was settled.
    pub(crate) changed: Option<Vec<String>>,
    /// When.
    pub(crate) at: u64,
}

/// All that is kept of one request.
#[derive(Debug)]
pub(crate) struct Entry {
    /// The SHA-256 of its id, which its files are named by.
    pub(crate) key: String,
    /// What began.
    pub(crate) begun: Begun,
    /// Whether a program was to be started.
    pub(crate) is_started: bool,
    /// Who took it.
    taken: Option<Taken>,
    /// What was answered.
    pub(crate) answered: Option<Answered>,
    /// How it was settled.
    pub(crate) settled: Option<Settled>,
    /// Whether something of it still runs.
    pub(crate) runs: bool,
}

/// The project a request is for, or the place of a new one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place<'given> {
    /// Its folder.
    pub(crate) root: &'given Path,
    /// Its id, when it is there.
    pub(crate) project: Option<&'given str>,
}

/// What is asked for, as far as it is held to what was asked before.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sought<'given> {
    /// The caller's id. Without one, only what else is open there is looked at.
    pub(crate) id: Option<&'given str>,
    /// The SHA-256 of what is asked for.
    pub(crate) inputs: &'given str,
    /// The SHA-256 of the document of the release that is to do it.
    pub(crate) document: &'given str,
    /// The project.
    pub(crate) place: Place<'given>,
}

/// A request that a process of this command is handed by the one that began it.
#[derive(Debug, Clone, Copy)]
pub struct Given<'given> {
    /// The SHA-256 of its id.
    pub key: &'given str,
    /// The process that began it and waits.
    pub parent: u32,
}

/// The requests of an installation.
#[derive(Debug)]
pub(crate) struct Ledger {
    home: PathBuf,
}

/// The requests as they are while the folder is held: a request begins and is settled by one who
/// holds it alone, so none is seen half way.
#[derive(Debug)]
pub(crate) struct View<'its> {
    ledger: &'its Ledger,
    // None when there is no folder yet, and then no request either.
    _held: Option<File>,
}

/// A request that began, and is held for as long as this program or one it started runs.
#[derive(Debug)]
pub(crate) struct Line {
    ledger: Ledger,
    /// The SHA-256 of its id.
    pub(crate) key: String,
    /// The id.
    pub(crate) id: String,
    _held: File,
}

/// What became of asking to begin.
#[derive(Debug)]
pub(crate) enum Turn {
    /// It began.
    Began(Line),
    /// It was asked before, and this came of it.
    Before(Box<Entry>),
}

impl Outcome {
    /// Its name in a file.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::NotDone => "not-done",
            Self::Failed => "failed",
            Self::Uncertain => "uncertain",
        }
    }
}

/// Whether the project `id` is at `root`, for certain.
fn is_there(root: &Path, id: &str) -> bool {
    let bytes = within(root, PROJECT, RECORD).ok().flatten();
    let its = bytes.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    its.is_some_and(|its| its.get("id").and_then(Value::as_str) == Some(id))
}

impl<'given> Place<'given> {
    /// That of the project `reading`.
    pub(crate) fn of(reading: &'given Reading) -> Self {
        Self {
            root: &reading.root,
            project: Some(&reading.id),
        }
    }
}

/// Now, in seconds from 1970.
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default()
}

/// Draws `count` random bytes, as hexadecimal digits.
///
/// # Errors
///
/// `unreadable`.
pub(crate) fn random(count: usize) -> Result<String, Refusal> {
    let from = Path::new(RANDOM);
    let mut bytes = vec![0; count];
    File::open(from)
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(Refusal::io("read", from))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The id `given` by the caller, or a new one.
///
/// # Errors
///
/// `usage` for one that is none, and `unreadable`.
pub(crate) fn id(given: Option<&str>) -> Result<String, Fault> {
    let Some(given) = given else {
        return Ok(format!("ignibyte-{}", random(16)?));
    };
    name("--id", given)?;
    Ok(given.to_owned())
}

/// Holds the text `given` by the option `option` to what an id is.
///
/// # Errors
///
/// `usage`.
pub(crate) fn name(option: &str, given: &str) -> Result<(), Fault> {
    if given.is_empty() || given.len() > LONGEST || given.contains(char::is_control) {
        return Err(usage(format!(
            "`{option}` has 1 to {LONGEST} bytes and no control character"
        )));
    }
    Ok(())
}

/// The SHA-256 of the request `fields`, whatever its id and the order it was written in.
pub(crate) fn inputs(fields: &Map<String, Value>) -> String {
    let sorted: BTreeMap<&String, &Value> = fields
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "id" | "schema"))
        .collect();
    let lines: Vec<String> = sorted
        .iter()
        .map(|(name, value)| format!("{name}\0{value}\n"))
        .collect();
    sha256(lines.concat().as_bytes())
}

/// The project's own files at `root` that are not what `before` has of them. `None` when they
/// cannot be told.
pub(crate) fn changed(
    root: &Path,
    before: Option<&BTreeMap<String, String>>,
) -> Option<Vec<String>> {
    let before = before?;
    let after = own_files(root).ok()?;
    let old = before
        .iter()
        .filter(|(path, holds)| after.get(*path) != Some(holds))
        .map(|(path, _)| path);
    let new = after.keys().filter(|path| !before.contains_key(*path));
    let mut all: Vec<String> = old.chain(new).cloned().collect();
    all.sort();
    Some(all)
}

impl Entry {
    /// What is known of it.
    fn kept(&self) -> Kept {
        if self.outcome() != Outcome::Uncertain {
            Kept::Closed
        } else if self.runs {
            Kept::Running
        } else {
            Kept::Open
        }
    }

    /// What came of it. An answer that settles does so by itself, for a call may be killed
    /// between its two files.
    pub(crate) fn outcome(&self) -> Outcome {
        let settled = self.settled.as_ref().map(|one| one.outcome.as_str());
        let answered = self.answered.as_ref().map(|one| one.outcome.as_str());
        match settled.or(answered) {
            Some("done") => Outcome::Done,
            Some("not-done") => Outcome::NotDone,
            Some("failed") => Outcome::Failed,
            _ => Outcome::Uncertain,
        }
    }

    /// Whether it stands in the way of the project `place`: it is of its folder, or of the same
    /// project in a folder that it was moved from. One that is still there beside it is a copy;
    /// one that cannot be looked at is not known to be.
    fn is_of(&self, place: Place<'_>) -> bool {
        let is_same = |id: &&str| place.project == Some(*id);
        let its = self.begun.project.as_deref().filter(is_same);
        self.begun.root == place.root || its.is_some_and(|id| !is_there(&self.begun.root, id))
    }

    /// Whether `sought` is this very request: the same inputs, in the same project, by the same
    /// release. Another project may have the folder by now.
    fn is_same(&self, sought: &Sought<'_>) -> bool {
        self.begun.inputs == sought.inputs
            && self.begun.document == sought.document
            && self.begun.root == sought.place.root
            && self.begun.project.as_deref() == sought.place.project
    }

    /// Why its files do not agree with each other, if they do not. What is not as this command
    /// writes it settles nothing.
    fn wrong(&self) -> Option<&'static str> {
        if let Some(one) = &self.answered {
            if !["done", "not-done", "failed", "uncertain"].contains(&one.outcome.as_str()) {
                return Some("its answer has no outcome that there is");
            }
            if !self.is_started && one.outcome != Outcome::NotDone.as_str() {
                return Some("it has an answer and was never started");
            }
        }
        if self.taken.is_some() && !self.is_started {
            return Some("it was taken and never started");
        }
        let one = self.settled.as_ref()?;
        let answered = self.answered.as_ref().map(|one| one.outcome.as_str());
        let is_sound = match one.by.as_str() {
            BY_ANSWER => {
                answered == Some(&one.outcome) && one.outcome != Outcome::Uncertain.as_str()
            }
            BY_LOOK => {
                one.outcome == Outcome::NotDone.as_str() && !self.is_started && answered.is_none()
            }
            BY_PERSON => {
                let is_told = one
                    .because
                    .as_ref()
                    .is_some_and(|why| !why.trim().is_empty());
                let outcomes = [Outcome::Done.as_str(), Outcome::NotDone.as_str()];
                is_told && self.is_started && outcomes.contains(&one.outcome.as_str())
            }
            _ => false,
        };
        (!is_sound).then_some("its settlement is none that there can be")
    }

    /// How far it came.
    fn stage(&self) -> Stage {
        if self.answered.is_some() || self.settled.is_some() {
            Stage::Over
        } else if self.taken.is_some() {
            Stage::Taken
        } else if self.is_started {
            Stage::Started
        } else {
            Stage::Begun
        }
    }

    /// The refusal of a request while this one is open.
    fn stands(&self, next: Next) -> Fault {
        let its = format!(
            "`{}` of {} began as `{}`",
            self.begun.operation,
            self.begun.root.display(),
            self.begun.id.escape_debug()
        );
        if next == Next::Busy {
            return Refusal::new(
                Its::Busy,
                format!("{its}, and a program of it still runs; ask again when it is over"),
            )
            .into();
        }
        Fault::new(
            Word::Unsettled,
            format!(
                "{its}, and nobody knows what came of it; nothing more is started there until \
                 `ignibyte reconcile` has settled it"
            ),
        )
    }
}

impl Ledger {
    /// That of the installation `home`.
    pub(crate) fn of(home: &Home) -> Self {
        Self {
            home: home.path().to_owned(),
        }
    }

    /// Its folder.
    fn folder(&self) -> PathBuf {
        self.home.join(FOLDER)
    }

    /// The path of the file `kind` of the request `key`.
    fn path(&self, key: &str, kind: &str) -> PathBuf {
        self.folder().join(format!("{key}.{kind}.json"))
    }

    /// Reads the file `kind` of the request `key`.
    fn read<T: DeserializeOwned>(&self, key: &str, kind: &str) -> Result<Option<T>, Refusal> {
        /// The one field that each file has.
        #[derive(Deserialize)]
        struct Head {
            schema: String,
        }
        let below = format!("{FOLDER}/{key}.{kind}.json");
        let Some(bytes) = within(&self.home, &below, MOST)? else {
            return Ok(None);
        };
        let unread = |why: String| self.unread(key, kind, &why);
        // By itself serde takes a list of the values for an object too.
        if bytes.first() != Some(&b'{') {
            return Err(unread("it is no JSON object".to_owned()));
        }
        let head: Head =
            serde_json::from_slice(&bytes).map_err(|error| unread(error.to_string()))?;
        if head.schema != SCHEMA {
            return Err(unread(format!("it is `{}`", head.schema.escape_debug())));
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| unread(error.to_string()))
    }

    /// Writes the new file `kind` of the request `key`, whole and to the disk.
    fn write(&self, key: &str, kind: &str, its: &impl Serialize) -> Result<(), Refusal> {
        files::write(&self.path(key, kind), written(its)?.as_bytes(), MODE)?;
        files::sync(&self.folder())
    }

    /// The refusal of the file `kind` of the request `key`, for `why`.
    fn unread(&self, key: &str, kind: &str, why: &str) -> Refusal {
        Refusal::new(
            Its::Malformed,
            format!(
                "{} is not as this command writes it: {why}; nothing that may write is started \
                 until it is restored",
                self.path(key, kind).display()
            ),
        )
    }

    /// Opens the folder, if it is there.
    fn opened(&self) -> Result<Option<File>, Refusal> {
        let path = self.folder();
        if !files::is_folder(&path)? {
            return Ok(None);
        }
        File::open(&path)
            .map(Some)
            .map_err(Refusal::io("open", &path))
    }

    /// The requests, to be looked at. Nobody begins or settles one meanwhile, which is never for
    /// long.
    ///
    /// # Errors
    ///
    /// `unreadable`, and what is in the folder's place.
    pub(crate) fn view(&self) -> Result<View<'_>, Refusal> {
        let held = self.opened()?;
        if let Some(folder) = &held {
            let path = self.folder();
            folder.lock_shared().map_err(Refusal::io("lock", &path))?;
        }
        Ok(View {
            ledger: self,
            _held: held,
        })
    }

    /// The requests, for the one who begins or settles one, and nobody beside.
    ///
    /// # Errors
    ///
    /// What [`Ledger::view`] refuses.
    pub(crate) fn alone(&self) -> Result<View<'_>, Refusal> {
        let held = self.opened()?;
        if let Some(folder) = &held {
            let path = self.folder();
            folder.lock().map_err(Refusal::io("lock", &path))?;
        }
        Ok(View {
            ledger: self,
            _held: held,
        })
    }

    /// The requests that have a file, by key.
    fn keys(&self) -> Result<BTreeSet<String>, Refusal> {
        let folder = self.folder();
        let mut keys = BTreeSet::new();
        if !files::is_folder(&folder)? {
            return Ok(keys);
        }
        for entry in fs::read_dir(&folder).map_err(Refusal::io("read", &folder))? {
            let name = entry
                .map_err(Refusal::io("read", &folder))?
                .file_name()
                .to_string_lossy()
                .into_owned();
            let its = name
                .strip_suffix(".json")
                .and_then(|name| name.split_once('.'))
                .filter(|(key, kind)| {
                    is_hex(key, DIGEST) && [BEGUN, STARTED, TAKEN, ANSWERED, SETTLED].contains(kind)
                });
            let Some((key, _)) = its else {
                return Err(Refusal::new(
                    Its::Exists,
                    format!(
                        "{} is no file of this command's, and the folder is its own; move it away",
                        folder.join(&name).display()
                    ),
                ));
            };
            keys.insert(key.to_owned());
        }
        Ok(keys)
    }

    /// All that is kept of the request `key`.
    fn entry(&self, key: &str) -> Result<Option<Entry>, Refusal> {
        let Some(begun) = self.read::<Begun>(key, BEGUN)? else {
            for kind in [STARTED, TAKEN, ANSWERED, SETTLED] {
                if files::there(&self.path(key, kind))? != There::Nothing {
                    return Err(self.unread(key, BEGUN, "it is gone, and the rest is there"));
                }
            }
            return Ok(None);
        };
        if sha256(begun.id.as_bytes()) != key {
            return Err(self.unread(key, BEGUN, "it is of another id than its name"));
        }
        let path = self.path(key, BEGUN);
        let file = File::open(&path).map_err(Refusal::io("open", &path))?;
        // Before the rest is read: once nobody holds it, nobody writes the rest. A look shares the
        // lock with another look, and never with what runs.
        let runs = match file.try_lock_shared() {
            Ok(()) => false,
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Error(error)) => return Err(Refusal::io("lock", &path)(error)),
        };
        let entry = Entry {
            key: key.to_owned(),
            begun,
            is_started: self.read::<Mark>(key, STARTED)?.is_some(),
            taken: self.read(key, TAKEN)?,
            answered: self.read(key, ANSWERED)?,
            settled: self.read(key, SETTLED)?,
            runs,
        };
        if let Some(why) = entry.wrong() {
            let kind = if entry.settled.is_some() {
                SETTLED
            } else if entry.answered.is_some() {
                ANSWERED
            } else {
                TAKEN
            };
            return Err(self.unread(key, kind, why));
        }
        Ok(Some(entry))
    }

    /// Makes the folder, when it is not there.
    fn make(&self) -> Result<(), Refusal> {
        let folder = self.folder();
        match fs::DirBuilder::new().mode(PRIVATE).create(&folder) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                Err(Refusal::io("make", &folder)(error))
            }
            _ => files::sync(&self.home),
        }
    }

    /// Begins `begun`, and keeps it on the disk before it comes back.
    ///
    /// # Errors
    ///
    /// What [`View::look`] refuses, and `unreadable`.
    pub(crate) fn begin(self, mut begun: Begun) -> Result<Turn, Fault> {
        self.make()?;
        SCHEMA.clone_into(&mut begun.schema);
        begun.files = own_files(&begun.root).ok();
        begun.at = now();
        let key = sha256(begun.id.as_bytes());
        let path = self.path(&key, BEGUN);
        let file = {
            let alone = self.alone()?;
            let sought = Sought {
                id: Some(&begun.id),
                inputs: &begun.inputs,
                document: &begun.document,
                place: Place {
                    root: &begun.root,
                    project: begun.project.as_deref(),
                },
            };
            if let Some(before) = alone.look(&sought)? {
                return Ok(Turn::Before(Box::new(before)));
            }
            let text = written(&begun)?;
            // It is held before anyone can find it.
            let file = files::locked(&path, text.as_bytes(), MODE)?;
            files::sync(&self.folder())?;
            file
        };
        // What is started keeps it, so that it is known for as long as any of it runs.
        fcntl_setfd(&file, FdFlags::empty())
            .map_err(|error| Refusal::io("keep", &path)(error.into()))?;
        Ok(Turn::Began(Line {
            ledger: self,
            key,
            id: begun.id,
            _held: file,
        }))
    }

    /// Takes the request `given` by the process that began it, which starts this one. `id` is the
    /// one of the request that came with it, where one does.
    ///
    /// # Errors
    ///
    /// `usage` when it is no request of that process, with `inputs`, that waits to be carried out,
    /// and when it was taken before.
    pub(crate) fn take(
        &self,
        given: Given<'_>,
        id: Option<&str>,
        inputs: &str,
    ) -> Result<(), Refusal> {
        let key = given.key;
        let alone = self.alone()?;
        let entry = if is_hex(key, DIGEST) {
            self.entry(key)?
        } else {
            None
        };
        let may_take = entry.is_some_and(|one| {
            let is_same = one.begun.inputs == inputs
                && id.is_none_or(|id| id == one.begun.id)
                && parent_id() == given.parent;
            core::takes(is_same, one.runs, one.stage())
        });
        if !may_take {
            return Err(Refusal::new(
                Its::Usage,
                "`--begun` and `--parent` are this command's own, for a request that it began and \
                 hands on once; leave them out",
            ));
        }
        alone.ledger.write(
            key,
            TAKEN,
            &Taken {
                schema: SCHEMA.to_owned(),
                by: process::id(),
                at: now(),
            },
        )
    }
}

/// `its` as a file has it.
fn written(its: &impl Serialize) -> Result<String, Refusal> {
    serde_json::to_string_pretty(its)
        .map(|text| text + "\n")
        .map_err(|error| Refusal::new(Its::Malformed, error.to_string()))
}

impl Mark {
    /// That it is so now.
    fn now() -> Self {
        Self {
            schema: SCHEMA.to_owned(),
            at: now(),
        }
    }
}

impl View<'_> {
    /// The request `id`, if it ever began.
    pub(crate) fn find(&self, id: &str) -> Result<Option<Entry>, Refusal> {
        self.ledger.entry(&sha256(id.as_bytes()))
    }

    /// Every request of which nobody knows what came, the oldest first.
    pub(crate) fn open(&self) -> Result<Vec<Entry>, Refusal> {
        let mut all = Vec::new();
        for key in self.ledger.keys()? {
            // By what its files say, and never by their names.
            let entry = self.ledger.entry(&key)?;
            all.extend(entry.filter(|one| one.outcome() == Outcome::Uncertain));
        }
        all.sort_by_key(|one| one.begun.at);
        Ok(all)
    }

    /// What was kept of the request `sought`, if it was asked before.
    ///
    /// # Errors
    ///
    /// `id-taken`, `unsettled`, `busy` and `malformed`.
    pub(crate) fn look(&self, sought: &Sought<'_>) -> Result<Option<Entry>, Fault> {
        let before = match sought.id {
            Some(id) => self.find(id)?,
            None => None,
        };
        let key = before.as_ref().map(|one| one.key.clone());
        let mut others = self.open()?;
        others.retain(|one| Some(&one.key) != key.as_ref() && one.is_of(sought.place));
        // What runs is told before what only waits for a person.
        others.sort_by_key(|one| !one.runs);
        let beside = others.first().map_or(Beside::Nothing, |one| {
            if one.runs {
                Beside::Running
            } else {
                Beside::Open
            }
        });
        let (kept, is_same) = before.as_ref().map_or((Kept::Nothing, false), |one| {
            (one.kept(), one.is_same(sought))
        });
        match (core::next(kept, is_same, beside), before) {
            (Next::Begin, _) => Ok(None),
            (Next::Repeat, before) => Ok(before),
            (Next::Taken, _) => Err(Fault::new(
                Word::IdTaken,
                format!(
                    "the id `{}` is of another request, of another project or of another release, \
                     and stays so; give this one an id of its own",
                    sought.id.unwrap_or_default().escape_debug()
                ),
            )),
            (next @ (Next::Busy | Next::Unsettled), before) => Err(before
                .or_else(|| others.into_iter().next())
                .map_or_else(|| usage("a request is open"), |one| one.stands(next))),
        }
    }

    /// Settles the request `key` for good. The folder is held for this one alone.
    ///
    /// # Errors
    ///
    /// `exists` when it was settled meanwhile, and `unreadable`.
    pub(crate) fn settle(&self, key: &str, mut its: Settled) -> Result<(), Refusal> {
        SCHEMA.clone_into(&mut its.schema);
        its.at = now();
        self.ledger.write(key, SETTLED, &its)
    }
}

impl Line {
    /// Keeps that a program is about to be started.
    ///
    /// # Errors
    ///
    /// `unreadable`, and then none is to be started.
    pub(crate) fn start(&self) -> Result<(), Refusal> {
        self.ledger.write(&self.key, STARTED, &Mark::now())
    }

    /// The process that took it, if one did.
    ///
    /// # Errors
    ///
    /// `unreadable` and `malformed`.
    pub(crate) fn taker(&self) -> Result<Option<u32>, Refusal> {
        let taken = self.ledger.read::<Taken>(&self.key, TAKEN)?;
        Ok(taken.map(|one| one.by))
    }

    /// Keeps what was answered, and settles the request when that says what came of it.
    ///
    /// # Errors
    ///
    /// `unreadable`. The request is then open.
    pub(crate) fn answer(&self, mut its: Answered, ended: Ended) -> Result<Outcome, Refusal> {
        let outcome = core::outcome(ended);
        SCHEMA.clone_into(&mut its.schema);
        outcome.as_str().clone_into(&mut its.outcome);
        its.at = now();
        let alone = self.ledger.alone()?;
        self.ledger.write(&self.key, ANSWERED, &its)?;
        if outcome != Outcome::Uncertain {
            alone.settle(
                &self.key,
                Settled {
                    outcome: outcome.as_str().to_owned(),
                    by: BY_ANSWER.to_owned(),
                    project: its.project.clone(),
                    ..Settled::default()
                },
            )?;
        }
        Ok(outcome)
    }

    /// Keeps that nothing was started, for `why`.
    ///
    /// # Errors
    ///
    /// `unreadable`.
    pub(crate) fn refused(&self, why: &Fault) -> Result<(), Refusal> {
        self.answer(
            Answered {
                word: Some(why.word().to_owned()),
                says: Some(why.says().to_owned()),
                exit: why.exit(),
                ..Answered::default()
            },
            Ended {
                said: Some(Said::Untouched),
                programs: Programs::Unnamed,
            },
        )
        .map(drop)
    }
}
