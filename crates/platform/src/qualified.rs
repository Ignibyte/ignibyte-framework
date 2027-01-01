//! `qualified/<engine>/<commit>.json`: that a release was seen to do all its work on this machine,
//! by this command and these native tools. It is for local development, and holds for as long as
//! each of them is what it was. No support of a release is said by it.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use ignibyte_adapter::ENGINE;
use ignibyte_pair::files;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::host;
use ignibyte_project::is_hex;
use ignibyte_project::sha256;
use ignibyte_project::within;
use serde::Deserialize;
use serde::Serialize;

use crate::engines::Engines;
use crate::fault::Fault;
use crate::fault::Word;
use crate::native;
use crate::native::At;
use crate::native::Host;
use crate::native::Selection;
use crate::native::Tool;

/// The folder, in an installation.
const FOLDER: &str = "qualified";

/// The schema of the file.
pub(crate) const SCHEMA: &str = "ignibyte.qualification/1";

/// The one scope that this command writes and honors.
pub(crate) const SCOPE: &str = "local-development";

/// What was seen of a release, one after another: each operation of the protocol.
pub(crate) const OPERATIONS: [&str; 6] = [
    "discover", "create", "scaffold", "build", "check", "workflow",
];

/// The most bytes of the file.
const MOST: u64 = 1024 * 1024;

/// The exit code of what was begun and is not as it was seen.
const FAILED: u8 = 1;

/// How many digits a SHA-256 has.
const DIGEST: usize = 64;

/// A program of the release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Program {
    /// Its name.
    pub(crate) name: String,
    /// The SHA-256 of its bytes.
    pub(crate) sha256: String,
}

/// An operation that was seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seen {
    /// Its name.
    pub(crate) operation: String,
    /// The SHA-256 of its last answer.
    pub(crate) answer: String,
    /// What the command saw for itself.
    pub(crate) saw: String,
}

/// The project that was made for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Probe {
    /// Its id.
    pub(crate) id: String,
    /// The word that was drawn for it, and that its built program answered with.
    pub(crate) word: String,
    /// The SHA-256 of its built program.
    pub(crate) program: String,
    /// The SHA-256 of its lock.
    pub(crate) lock: String,
}

/// What the file says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Qualification {
    /// `ignibyte.qualification/1`.
    pub(crate) schema: String,
    /// What it is good for.
    pub(crate) scope: String,
    /// The engine.
    pub(crate) engine: String,
    /// The commit of the release.
    pub(crate) release: String,
    /// The SHA-256 of the release's document.
    pub(crate) document: String,
    /// The release's programs here.
    #[serde(deserialize_with = "ignibyte_project::objects")]
    pub(crate) programs: Vec<Program>,
    /// The SHA-256 of this command.
    pub(crate) command: String,
    /// The machine.
    pub(crate) host: Host,
    /// Each native tool that was used, and each browser.
    #[serde(deserialize_with = "ignibyte_project::objects")]
    pub(crate) tools: Vec<Tool>,
    /// What selected the compiler among them.
    pub(crate) selection: Selection,
    /// Each operation.
    #[serde(deserialize_with = "ignibyte_project::objects")]
    pub(crate) operations: Vec<Seen>,
    /// The project that was made.
    pub(crate) probe: Probe,
    /// When it began and when it was over, in seconds from 1970.
    pub(crate) began: u64,
    /// The end.
    pub(crate) ended: u64,
    /// The SHA-256 of all the rest, which tells that something in it was changed or copied into
    /// it. It is no signature: the machine's owner can write another.
    pub(crate) seal: String,
}

impl Qualification {
    /// The SHA-256 of all of it but the seal.
    fn sealed(&self) -> Result<String, Refusal> {
        let bare = Self {
            seal: String::new(),
            ..self.clone()
        };
        serde_json::to_vec(&bare)
            .map(|bytes| sha256(&bytes))
            .map_err(|error| Refusal::new(Its::Malformed, error.to_string()))
    }

    /// Holds the new project `root`, which is there now, to the compiler that was seen.
    ///
    /// # Errors
    ///
    /// `unqualified` when it selects another.
    pub(crate) fn selects(&self, root: &Path) -> Result<(), Fault> {
        let into = root.parent().unwrap_or(root);
        let now = Selection::of(root, into)?;
        let compiler = native::sysroot(At {
            folder: root,
            toolchain: None,
        })?;
        let is_seen = self.tools.iter().any(|one| one.path == compiler);
        if now == self.selection && is_seen {
            return Ok(());
        }
        Err(Fault::told(
            Word::Unqualified.as_str(),
            format!(
                "{} was made and selects another compiler than the one that was seen, {}",
                root.display(),
                compiler.display()
            ),
            FAILED,
        ))
    }
}

/// Where the file of the release `release` of `engine` is, from the installation's folder.
fn below(engine: &str, release: &str) -> String {
    format!("{FOLDER}/{engine}/{release}.json")
}

/// The programs that the release `release` of the command's own engine has here, by its document.
pub(crate) fn programs(engines: &Engines, release: &str) -> Vec<Program> {
    let target = host();
    let its = engines
        .own
        .iter()
        .find(|one| one.known.provider.revision == release);
    let tools = its.map(|one| one.known.provider.tools.as_slice());
    let mut all = Vec::new();
    for tool in tools.unwrap_or_default() {
        for build in tool.builds.iter().filter(|build| build.target == target) {
            all.push(Program {
                name: tool.name.clone(),
                sha256: build.sha256.clone(),
            });
        }
    }
    all
}

impl Engines {
    /// What was seen of the release `release` of `engine` here, held to what is so now, for a new
    /// project in the folder `into`, made from `starter` when one is given. No program of a release
    /// is started; a tool may be asked what it is.
    ///
    /// # Errors
    ///
    /// `unqualified`, with what was never seen, or what is another now.
    pub(crate) fn qualified(
        &self,
        engine: &str,
        release: &str,
        into: &Path,
        starter: Option<&Path>,
    ) -> Result<Qualification, Fault> {
        self.seen(engine, release, into, starter).map_err(|why| {
            Fault::new(
                Word::Unqualified,
                format!(
                    "the release {} of `{}` makes no new project here: {why}; that it is installed \
                     or chosen is not enough, and `ignibyte qualify` sees whether it works",
                    release.escape_debug(),
                    engine.escape_debug()
                ),
            )
        })
    }

    /// What [`Engines::qualified`] gives, or only why there is none.
    pub(crate) fn seen(
        &self,
        engine: &str,
        release: &str,
        into: &Path,
        starter: Option<&Path>,
    ) -> Result<Qualification, String> {
        if engine != ENGINE {
            return Err(format!(
                "this command has no native procedure to see `{}` at work, and what an adapter \
                 says of itself is none",
                engine.escape_debug()
            ));
        }
        self.program().map_err(|why| why.to_string())?;
        let kept = self
            .kept(engine, release)
            .map_err(|why| format!("what was seen of it cannot be read: {why}"))?
            .ok_or("it was never seen to work on this machine")?;
        match self.lapsed(&kept, engine, release, (into, starter)) {
            None => Ok(kept),
            Some(why) => Err(why),
        }
    }

    /// What was seen of the release `release` of `engine`, if anything was.
    fn kept(&self, engine: &str, release: &str) -> Result<Option<Qualification>, Refusal> {
        let below = below(engine, release);
        let Some(bytes) = within(self.home.path(), &below, MOST)? else {
            return Ok(None);
        };
        let malformed = |why: String| Refusal::new(Its::Malformed, why);
        // By itself serde takes a list of the values for an object too.
        if bytes.first() != Some(&b'{') {
            return Err(malformed(format!("{below} is no JSON object")));
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| malformed(format!("{below}: {error}")))
    }

    /// The first thing that is not as `kept` has it.
    fn lapsed(
        &self,
        kept: &Qualification,
        engine: &str,
        release: &str,
        (into, starter): (&Path, Option<&Path>),
    ) -> Option<String> {
        let other = |what: &str| Some(format!("{what} is another than the one that was seen"));
        if kept.schema != SCHEMA {
            return Some(format!(
                "what was seen of it is `{}`, and this command knows `{SCHEMA}`",
                kept.schema.escape_debug()
            ));
        }
        if kept.scope != SCOPE {
            return Some(format!(
                "it is said to be good for `{}`, and this command honors `{SCOPE}` alone",
                kept.scope.escape_debug()
            ));
        }
        let names: Vec<&str> = kept
            .operations
            .iter()
            .map(|one| one.operation.as_str())
            .collect();
        let digests = kept.operations.iter().map(|one| &one.answer);
        let mut digests = digests.chain([&kept.probe.program, &kept.probe.lock]);
        if names != OPERATIONS || !digests.all(|one| is_hex(one, DIGEST)) {
            return Some("not all of its work was seen".to_owned());
        }
        if kept.engine != engine || kept.release != release {
            return other("the release");
        }
        if kept.document != self.document(engine, release) {
            return other("the release's document");
        }
        if kept.programs != programs(self, release) || kept.programs.is_empty() {
            return other("a program of the release");
        }
        if kept.command != self.choices.program {
            return other("this command");
        }
        match Host::here() {
            Ok(host) if host == kept.host => {}
            Ok(_) => return other("the machine or its system"),
            Err(why) => return Some(format!("the machine cannot be told: {why}")),
        }
        match kept.selection.differs(into, starter) {
            Ok(None) => {}
            Ok(Some(what)) => return Some(format!("{what} may select another compiler")),
            Err(why) => return Some(format!("what selects the compiler cannot be told: {why}")),
        }
        // The tools that a project there would use: its own file selects the compiler, whatever
        // the machine's default is.
        let at = At {
            folder: into,
            toolchain: native::channel(&kept.tools),
        };
        let number = native::number(&kept.tools).unwrap_or_default();
        let used = native::tools(at).and_then(|mut all| {
            all.extend(native::browsers(number)?);
            Ok(all)
        });
        let used = match used {
            Ok(used) => used,
            Err(why) => return Some(format!("a native tool cannot be told: {why}")),
        };
        for (at, tool) in used.iter().enumerate() {
            if kept.tools.get(at) != Some(tool) {
                return other(&format!("the native tool `{}`", tool.name));
            }
        }
        if kept.tools.len() != used.len() {
            return Some("it names a tool that no project uses".to_owned());
        }
        // Last, so that what is another by now is told by its name.
        if kept.sealed().is_ok_and(|seal| seal == kept.seal) {
            return None;
        }
        Some(
            "what was written of it was changed since: its seal is not that of the rest".to_owned(),
        )
    }

    /// Keeps `its`, whole, in place of what was seen of the release before, once all of it holds for
    /// a new project in the folder `into`, made from `starter`: what does not is never written, and
    /// what was there stays. The installation is held by the caller, and read since.
    ///
    /// # Errors
    ///
    /// `unqualified` with what does not hold, `unreadable`, and `exists` for what is someone's.
    pub(crate) fn qualify(
        &self,
        its: Qualification,
        into: &Path,
        starter: Option<&Path>,
    ) -> Result<(), Fault> {
        let its = Qualification {
            seal: its.sealed()?,
            ..its
        };
        self.sound(&its.engine, &its.release)?;
        if let Some(why) = self.lapsed(&its, &its.engine, &its.release, (into, starter)) {
            return Err(Fault::new(
                Word::Unqualified,
                format!("it was seen to work, and is not qualified: {why}"),
            ));
        }
        let text = serde_json::to_string_pretty(&its)
            .map_err(|error| Refusal::new(Its::Malformed, error.to_string()))?
            + "\n";
        let path = self.home.path().join(below(&its.engine, &its.release));
        let folder = path.parent().unwrap_or(self.home.path());
        for one in [self.home.path().join(FOLDER), folder.to_owned()] {
            if !files::is_folder(&one)? {
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&one)
                    .map_err(Refusal::io("make", &one))?;
            }
        }
        let pending = folder.join(format!(".pending.{}", sha256(text.as_bytes())));
        files::write(&pending, text.as_bytes(), files::PLAIN)?;
        fs::rename(&pending, &path).map_err(Refusal::io("write", &path))?;
        Ok(files::sync(folder)?)
    }
}
