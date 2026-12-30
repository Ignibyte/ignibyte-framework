//! What the hooks of a client told, in order, for as long as a run needs it:
//! `target/ignibyte/heard.jsonl`. It holds ids, digests and the order of things, and
//! no page, no name of a page and no input of a call. Git never sees it.

use std::fs::File;
use std::fs::OpenOptions;
use std::path::Path;

use rustal_wf::Draft;
use rustal_wf::Passage;
use serde::Deserialize;
use serde::Serialize;

use crate::error::Error;
use crate::workflow::git;

/// The file, in what `ignibyte` keeps for itself.
const FILE: &str = "heard.jsonl";

/// The folder of the printed pages beside it.
const PAGES: &str = "pages";

/// How many entries are kept while no run is open.
const IDLE: usize = 400;

/// The agent of a client that made a call.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Agent {
    /// The one the user speaks to.
    Main,
    /// One that another began, by its id and its type.
    Child(String, String),
    /// The client named half of one.
    Unclear,
}

/// Whose a call is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Who {
    /// The session.
    pub(super) session: String,
    /// The agent in it.
    pub(super) agent: Agent,
}

/// Which client a call is of.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Client {
    /// Claude Code.
    Claude,
    /// Codex.
    Codex,
}

/// A call of a tool, as one report has it. What the client left out, or sent empty,
/// is none, and such a call shows nothing.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Call {
    /// The client.
    pub(super) client: Client,
    /// Whose it is.
    pub(super) who: Option<Who>,
    /// The turn, or the prompt, it is of.
    pub(super) turn: Option<String>,
    /// Its id.
    pub(super) id: Option<String>,
    /// The tool.
    pub(super) tool: Option<String>,
    /// The digest of its input.
    pub(super) input: String,
}

impl Call {
    /// Whether nothing of it is left out.
    pub(super) fn is_whole(&self) -> bool {
        let agent = self.who.as_ref().map(|who| &who.agent);
        agent.is_some_and(|agent| *agent != Agent::Unclear)
            && self.turn.is_some()
            && self.id.is_some()
            && self.tool.is_some()
    }
}

/// What a call does, as far as a reading goes.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Act {
    /// It reads, and nothing else.
    Read,
    /// It names pages, and nothing else.
    Took,
    /// It begins another agent, or waits for one.
    Agents,
    /// It reads or names among other things, so it shows nothing.
    Loud,
    /// It does something else.
    Other,
}

/// A page that was handed to an agent of Codex.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Delivery {
    /// The reading.
    pub(super) reading: String,
    /// The digest of the challenge in it.
    pub(super) challenge: String,
}

/// A request of a model.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Request {
    /// Whose it is.
    pub(super) who: Option<Who>,
    /// The turn it is of.
    pub(super) turn: Option<String>,
    /// The thread it is of.
    pub(super) thread: Option<String>,
    /// Its id.
    pub(super) id: Option<String>,
    /// Which attempt it is, from 1.
    pub(super) attempt: Option<u64>,
    /// What it is for: `sampling`.
    pub(super) kind: Option<String>,
}

/// A page that was printed.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Printed {
    /// The run it was printed for.
    pub(super) run: String,
    /// The reading.
    pub(super) reading: String,
    /// The digest of the page.
    pub(super) page: String,
    /// The digest of all that was printed.
    pub(super) frame: String,
    /// The digest of the token at its end.
    pub(super) token: String,
    /// The passages on it.
    pub(super) passages: Vec<Passage>,
}

/// What a batch says of one of its calls.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Reported {
    /// The call.
    pub(super) call: Call,
    /// The digest of the one text the model is given of it; none when there is no
    /// one text.
    pub(super) output: Option<String>,
}

/// One thing that happened.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "what", rename_all = "lowercase")]
pub(super) enum What {
    /// A call is about to be made.
    Before {
        /// The call.
        call: Call,
        /// What it does.
        act: Act,
        /// The digests of the names of pages in what it runs.
        names: Vec<String>,
    },
    /// A call is over.
    After {
        /// The call.
        call: Call,
        /// The digests of the challenges in what it gave.
        holds: Vec<String>,
        /// The page that was handed over with its result.
        delivery: Option<Delivery>,
    },
    /// A call failed, or was refused.
    Closed {
        /// Its id.
        id: Option<String>,
    },
    /// The calls of one answer of Claude Code are over.
    Batch {
        /// Each of them.
        calls: Vec<Reported>,
    },
    /// A model was asked.
    Asked {
        /// The request.
        request: Request,
    },
    /// Its answer ended.
    Answered {
        /// The request.
        request: Request,
        /// How it ended: `completed`.
        status: Option<String>,
        /// The answer's id.
        response: Option<String>,
    },
    /// A hook waited for the answer a call is in, and let the call through.
    Admitted {
        /// The call's id.
        id: String,
        /// The id of the request whose answer it is in.
        request: String,
        /// Which attempt of it.
        attempt: u64,
        /// The answer's id.
        response: String,
    },
    /// A child began.
    Started {
        /// It.
        who: Option<Who>,
    },
    /// A child ended.
    Stopped {
        /// It.
        who: Option<Who>,
    },
    /// What a session's agents know was cut, or the session began or ended.
    Ended {
        /// The session.
        session: Option<String>,
        /// Whether the client itself began anew, so that no call or child of before
        /// still runs.
        is_new: bool,
    },
    /// The user stopped an answer, or it broke off.
    Interrupted {
        /// The session.
        session: Option<String>,
    },
    /// A page was printed.
    Printed(Printed),
    /// Drafts were seen for the first time while these calls ran.
    Seen {
        /// The run.
        run: String,
        /// The drafts.
        drafts: Vec<Draft>,
        /// The ids of the calls.
        calls: Vec<String>,
    },
    /// What was seen at an entry is in the run's record.
    Settled {
        /// The entry's `at`.
        seen: String,
    },
    /// A page came back, and is in the run's record.
    Taken {
        /// The reading.
        reading: String,
        /// The digest of what named it.
        name: String,
    },
    /// A page that had come back was named again, which voids it.
    Voided {
        /// The reading.
        reading: String,
    },
    /// Another program sent its hook what this does not read.
    #[serde(other)]
    Unread,
}

/// One entry.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Entry {
    /// When it was written, in nanoseconds, and by which process: no two are the
    /// same.
    pub(super) at: String,
    /// What happened.
    #[serde(flatten)]
    pub(super) what: What,
}

impl Entry {
    /// The nanoseconds of it.
    pub(super) fn nanoseconds(&self) -> u128 {
        let (at, _) = self.at.split_once('-').unwrap_or_default();
        at.parse().unwrap_or_default()
    }
}

/// The log, locked until it is dropped.
#[derive(Debug)]
pub(super) struct Log {
    /// The file.
    file: File,
    /// What it holds.
    pub(super) entries: Vec<Entry>,
}

impl Log {
    /// The log of the app at `root`, once no other call holds it.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be opened, locked or read.
    pub(super) fn open(root: &Path) -> Result<Self, Error> {
        use std::io::Read as _;

        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(git::scratch(root)?.join(FILE))
            .map_err(Error::io(format!("open {FILE}")))?;
        file.lock().map_err(Error::io(format!("lock {FILE}")))?;
        let mut text = String::new();
        file.read_to_string(&mut text)
            .map_err(Error::io(format!("read {FILE}")))?;
        let entries = text
            .lines()
            .map(|line| {
                // A line that does not read cuts what every session showed.
                serde_json::from_str(line).unwrap_or_else(|_| Entry {
                    at: String::new(),
                    what: What::Unread,
                })
            })
            .collect();
        Ok(Self { file, entries })
    }

    /// Adds `what`, and gives its place.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be written.
    pub(super) fn add(&mut self, what: What) -> Result<usize, Error> {
        use std::io::Write as _;

        let entry = Entry { at: moment(), what };
        let line = serde_json::to_string(&entry)
            .map_err(|error| Error::Recipe(format!("what a hook heard: {error}")))?;
        writeln!(self.file, "{line}").map_err(Error::io(format!("write {FILE}")))?;
        self.entries.push(entry);
        Ok(self.entries.len().saturating_sub(1))
    }

    /// Lets go of what no run needs: all but the last entries, while none is open.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be written.
    pub(super) fn trim(&mut self) -> Result<(), Error> {
        let over = self.entries.len().saturating_sub(IDLE);
        if over < IDLE {
            return Ok(());
        }
        self.file
            .set_len(0)
            .map_err(Error::io(format!("write {FILE}")))?;
        let kept = self.entries.split_off(over);
        self.entries.clear();
        for entry in kept {
            self.add(entry.what)?;
        }
        Ok(())
    }
}

/// Now, as no other entry has it.
fn moment() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}-{}", now.as_nanos(), std::process::id())
}

/// The file of the page of the reading `reading`.
///
/// # Errors
///
/// [`Error::Io`] when its folder cannot be made.
pub(super) fn page(root: &Path, reading: &str) -> Result<std::path::PathBuf, Error> {
    let folder = git::scratch(root)?.join(PAGES);
    std::fs::create_dir_all(&folder).map_err(Error::io(format!("make {PAGES}")))?;
    Ok(folder.join(format!("{reading}.page")))
}

/// `count` bytes no one can guess, in hex.
///
/// # Errors
///
/// [`Error::Io`] when the system gives none.
pub(super) fn random<const COUNT: usize>() -> Result<String, Error> {
    use std::io::Read as _;

    let fault = || Error::io("read /dev/urandom");
    let mut bytes = [0; COUNT];
    File::open("/dev/urandom")
        .map_err(fault())?
        .read_exact(&mut bytes)
        .map_err(fault())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
