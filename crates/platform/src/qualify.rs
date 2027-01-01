//! `qualify`: a release seen to do all its work on this machine, in a new project of its own. What
//! an answer says is not taken for it: this command looks at the files, the lock, the built
//! program and the run for itself, by a word that it drew for this run alone. It installs nothing.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_adapter::ENGINE;
use ignibyte_adapter::Effect;
use ignibyte_adapter::Response;
use ignibyte_adapter::answer;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use crate::ask;
use crate::database::Database;
use crate::engines::Engines;
use crate::fault::Fault;
use crate::fault::Word;
use crate::home::Home;
use crate::ledger;
use crate::ledger::Ledger;
use crate::ledger::Place;
use crate::ledger::Sought;
use crate::native;
use crate::native::At;
use crate::native::Host;
use crate::native::Selection;
use crate::native::Tool;
use crate::paths;
use crate::probe;
use crate::qualified;
use crate::qualified::OPERATIONS;
use crate::qualified::Probe;
use crate::qualified::Qualification;
use crate::qualified::SCHEMA;
use crate::qualified::SCOPE;
use crate::qualified::Seen;
use crate::work;

/// The exit code of what was begun and is not as it has to be.
const FAILED: u8 = 1;

/// The name of the project.
const NAME: &str = "probe";

/// How many letters are drawn.
const LETTERS: usize = 10;

/// The checks that an app's own gate has, each by its name.
const CHECKS: [&str; 16] = [
    "generated",
    "markup",
    "scaffold",
    "handbuilt",
    "data",
    "views",
    "surface",
    "trace",
    "wiki",
    "fmt",
    "clippy",
    "types",
    "lint",
    "likeness",
    "scenarios",
    "audit",
];

/// What `qualify` is given.
#[derive(Debug, Default)]
pub struct Trial {
    /// A new folder, which the project and its database are made in.
    pub folder: PathBuf,
    /// The engine.
    pub engine: String,
    /// The release, in place of the chosen one.
    pub release: Option<String>,
    /// A checkout of the starter, in place of the download.
    pub starter: Option<PathBuf>,
    /// Whether cargo and npm are told to ask no network as the project is made and built. Nothing
    /// else is kept from it.
    pub is_offline: bool,
}

/// That what was seen is not enough.
fn unseen(says: impl Into<String>) -> Fault {
    Fault::told(Word::Unqualified.as_str(), says, FAILED)
}

/// A letter for the two hexadecimal digits `pair`.
fn letter(pair: &[u8]) -> char {
    let value = pair.iter().fold(0_u32, |sum, digit| {
        sum * 16 + char::from(*digit).to_digit(16).unwrap_or_default()
    });
    char::from_digit(value % 26 + 10, 36).unwrap_or('x')
}

/// A run: what it stands on, and what it saw so far.
struct Run<'its> {
    engines: &'its Engines,
    release: &'its str,
    root: PathBuf,
    word: String,
    is_offline: bool,
    seen: Vec<Seen>,
    /// Says what is being done.
    say: &'its dyn Fn(&str),
}

/// What a whole run leaves to be kept.
struct Done {
    probe: Probe,
    browsers: Vec<Tool>,
    /// The tools, as they were before the project was built.
    tools: Vec<Tool>,
}

impl Run<'_> {
    /// Gives the release's own adapter, which is in this program, a request for `operation`, and
    /// gives its answer, which has to be done, with the SHA-256 of it.
    fn ask(&self, operation: &str, fields: Value) -> Result<(Response, String), Fault> {
        (self.say)(operation);
        let mut fields: Map<String, Value> = match fields {
            Value::Object(fields) => fields,
            _ => Map::new(),
        };
        fields.insert("engine".to_owned(), ENGINE.into());
        if operation != "create" {
            fields.insert("project".to_owned(), paths::text(&self.root)?.into());
        }
        let request = ask::request(&ledger::id(None)?, operation, fields);
        let bytes = Value::Object(request).to_string();
        let response = answer(&self.engines.home.releases(), bytes.as_bytes());
        let text = serde_json::to_string(&response)
            .map_err(|error| unseen(format!("`{operation}`: {error}")))?;
        if let Some(why) = &response.error {
            let wrong: Vec<&str> = response
                .diagnostics
                .iter()
                .map(|one| one.says.as_str())
                .collect();
            return Err(unseen(format!(
                "`{operation}` was not done: {}: {}\n{}",
                why.word,
                why.says,
                wrong.join("\n")
            )));
        }
        let is_its = response.project.as_ref().is_some_and(|its| {
            its.root == self.root && its.revision == self.release && its.engine == ENGINE
        });
        if !is_its {
            return Err(unseen(format!("`{operation}` is of another project")));
        }
        Ok((response, sha256(text.as_bytes())))
    }

    /// Keeps what was seen of `operation`, by its last answer.
    fn saw(&mut self, operation: &str, answer: String, saw: &str) {
        self.seen.retain(|one| one.operation != operation);
        self.seen.push(Seen {
            operation: operation.to_owned(),
            answer,
            saw: saw.to_owned(),
        });
    }

    /// Runs the recipe `arguments`.
    fn grow(&self, arguments: &[String]) -> Result<(Response, String), Fault> {
        self.ask("scaffold", json!({ "arguments": arguments }))
    }

    /// The project, read from its own record and held to its release and its lock.
    fn reading(&self) -> Result<Reading, Fault> {
        let its = self
            .engines
            .project(&self.root, Some(ENGINE), /* is_locked */ true)?;
        if its.root == self.root && its.revision == self.release {
            return Ok(its);
        }
        Err(unseen("the new project is recorded as another"))
    }

    /// Runs git in the project, with no setting of anyone's, and gives what it says.
    fn git(&self, arguments: &[&str]) -> Result<String, Fault> {
        let git = ignibyte_adapter::find("git").ok_or_else(|| unseen("there is no `git`"))?;
        let output = native::command(&git, &[], &self.root)
            .args(["-c", "user.name=Ignibyte"])
            .args(["-c", "user.email=qualify@example.invalid"])
            .args(arguments)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .map_err(Refusal::io("start", &git))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
        }
        Err(unseen(format!(
            "git: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }

    /// Makes the project, and grows the page of this run in it.
    fn make(&mut self, trial: &Trial, into: &Path) -> Result<Reading, Fault> {
        let mut fields = Map::new();
        fields.insert("release".to_owned(), self.release.into());
        fields.insert("into".to_owned(), paths::text(into)?.into());
        fields.insert("name".to_owned(), NAME.into());
        if let Some(starter) = &trial.starter {
            let starter = fs::canonicalize(starter).map_err(Refusal::io("find", starter))?;
            fields.insert("starter".to_owned(), paths::text(&starter)?.into());
        }
        if self.is_offline {
            fields.insert("offline".to_owned(), true.into());
        }
        let (_, digest) = self.ask("create", Value::Object(fields))?;
        let reading = self.reading()?;
        self.saw("create", digest, "the project by its own record and lock");
        let (found, digest) = self.ask("discover", json!({ "prerequisites": true }))?;
        if found.effect != Effect::None {
            return Err(unseen("`discover` wrote"));
        }
        self.saw("discover", digest, "the project, and nothing written");
        for recipe in probe::recipes(&self.word) {
            self.grow(&recipe)?;
        }
        Ok(reading)
    }

    /// Builds the project, and asks the built program for the page of this run.
    fn build(&mut self) -> Result<(PathBuf, String), Fault> {
        let fields = if self.is_offline {
            json!({ "offline": true })
        } else {
            json!({})
        };
        let (built, digest) = self.ask("build", fields)?;
        let told = built.result.unwrap_or_default();
        let binaries = told.get("binaries").and_then(Value::as_array);
        let [binary] = binaries.map(Vec::as_slice).unwrap_or_default() else {
            return Err(unseen("`build` made not one program"));
        };
        let field = |name: &str| binary.get(name).and_then(Value::as_str).unwrap_or_default();
        let path = PathBuf::from(field("path"));
        let is = sha256_of(&path)?.unwrap_or_default();
        let is_its = path.starts_with(&self.root) && is == field("sha256");
        if !is_its || !native::is_native(&path)? {
            return Err(unseen(
                "the built program is not the one that `build` tells of, or is none of this \
                 machine's",
            ));
        }
        let output = native::command(&path, &["route:list", "--json"], &self.root)
            .output()
            .map_err(Refusal::io("start", &path))?;
        let routes = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() || !routes.contains(&probe::path(&self.word)) {
            return Err(unseen(
                "the built program does not answer with the page of this run",
            ));
        }
        self.saw(
            "build",
            digest,
            "the built program answered with the page of this run",
        );
        Ok((path, is))
    }

    /// Runs the project's own gate on `database`, once that is seen to be this run's and empty.
    fn check(&mut self, database: &Database, program: &Path) -> Result<(), Fault> {
        let path = self.root.join(probe::SCENARIO);
        if sha256_of(&path)?.is_none() {
            return Err(unseen("`scaffold` left no scenario to write"));
        }
        fs::write(&path, probe::scenario(&self.word)).map_err(Refusal::io("write", &path))?;
        let (_, digest) = self.grow(&["surface".to_owned()])?;
        let surface = self.root.join("surface.jsonl");
        let text = fs::read_to_string(&surface).map_err(Refusal::io("read", &surface))?;
        if !text.contains(&probe::path(&self.word)) {
            return Err(unseen("the app's surface has not the page of this run"));
        }
        self.saw("scaffold", digest, "the page of this run in the surface");
        (self.say)("looking at the database that `check` empties");
        database.is_reached(program, &self.root)?;
        database.is_disposable(&self.root)?;
        let (checked, digest) = self.ask("check", json!({}))?;
        let told = checked.result.unwrap_or_default();
        let all = told.get("checks").and_then(Value::as_array);
        let green: Vec<&str> = all
            .into_iter()
            .flatten()
            .filter(|one| one.get("passed") == Some(&Value::Bool(true)))
            .filter_map(|one| one.get("name").and_then(Value::as_str))
            .collect();
        if green != CHECKS {
            return Err(unseen(format!("`check` was green of {}", green.join(", "))));
        }
        database.was_used()?;
        self.saw("check", digest, "each of its checks green, by name");
        Ok(())
    }

    /// Works a change as a run, as far as its state, and abandons it.
    fn flow(&mut self) -> Result<(), Fault> {
        self.grow(&probe::change())?;
        // The app's own `.gitignore` has it too, and could say otherwise: so git is asked below,
        // before anything is committed. A pathspec that names an ignored file is an error of git's.
        let exclude = self.root.join(".git/info/exclude");
        fs::create_dir_all(self.root.join(".git/info"))
            .and_then(|()| fs::write(&exclude, "/.env\n"))
            .map_err(Refusal::io("write", &exclude))?;
        self.git(&["add", "--all", "--", "."])?;
        if !self.git(&["ls-files", "--", ".env"])?.is_empty() {
            return Err(unseen("git has the app's `.env`"));
        }
        self.git(&["commit", "--quiet", "--message", "The page of this run"])?;
        let flow = |arguments: &[&str]| self.ask("workflow", json!({ "arguments": arguments }));
        flow(&["start", probe::CHANGE])?;
        let (state, _) = flow(&["status"])?;
        let says = state.started.last().map(|one| one.said.tail.as_str());
        let run = self
            .root
            .join("runs")
            .join(format!("{}.run.jsonl", probe::CHANGE));
        let kept = fs::read_to_string(&run).map_err(Refusal::io("read", &run))?;
        if !says.unwrap_or_default().contains(probe::CHANGE) || kept.trim().is_empty() {
            return Err(unseen("the run that was begun is not there"));
        }
        let (_, digest) = flow(&["abandon", "--because", "It was for the qualification."])?;
        let now = fs::read_to_string(&run).map_err(Refusal::io("read", &run))?;
        if !now.starts_with(&kept) || now.len() <= kept.len() {
            return Err(unseen("the run's record was not carried on"));
        }
        self.saw("workflow", digest, "the run's own record, begun and ended");
        Ok(())
    }

    /// The browsers that the project's own Playwright runs, and no other.
    fn browsers(&self) -> Result<Vec<Tool>, Fault> {
        let node = ignibyte_adapter::find("node").ok_or_else(|| unseen("there is no `node`"))?;
        let asks = "console.log(require('@playwright/test').chromium.executablePath())";
        let output = native::command(&node, &["-e", asks], &self.root)
            .output()
            .map_err(Refusal::io("start", &node))?;
        let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        let number = native::numbered(&path)
            .ok_or_else(|| unseen("the browser of the scenarios is not found"))?;
        let all = native::browsers(&number)?;
        // Each choice looks where Playwright keeps them, so the project has to look there too.
        let path = fs::canonicalize(&path).map_err(Refusal::io("find", &path))?;
        if all.iter().any(|one| path.starts_with(&one.path)) {
            return Ok(all);
        }
        Err(unseen(
            "the scenarios' browser is not where Playwright keeps its own",
        ))
    }

    /// The tools as the project finds them, which its own files select.
    fn tools(&self) -> Result<Vec<Tool>, Fault> {
        Ok(native::tools(At {
            folder: &self.root,
            toolchain: None,
        })?)
    }

    /// Goes through the six operations, in `folder` and on `database`.
    fn all(&mut self, trial: &Trial, folder: &Path, database: &Database) -> Result<Done, Fault> {
        let reading = self.make(trial, folder)?;
        (self.say)("looking at the native tools that the project uses");
        let tools = self.tools()?;
        database.give(&self.root)?;
        let (path, program) = self.build()?;
        self.check(database, &path)?;
        self.flow()?;
        let now = self.reading()?;
        if now.id != reading.id || now.lock.sha256 != reading.lock.sha256 {
            return Err(unseen("the project's record or its lock changed meanwhile"));
        }
        Ok(Done {
            probe: Probe {
                id: reading.id,
                word: self.word.clone(),
                program,
                lock: reading.lock.sha256,
            },
            browsers: self.browsers()?,
            tools,
        })
    }
}

/// Refuses the release `release` of `engine` when this command cannot see it at work: one of another
/// engine, and one whose programs are no native ones of this machine.
fn fits(engines: &Engines, engine: &str, release: &str) -> Result<(), Fault> {
    engines.sound(engine, release)?;
    if engine != ENGINE {
        return Err(Fault::new(
            Word::Unqualified,
            format!(
                "this command has no native procedure to see `{}` at work, and what an adapter \
                 says of itself is none",
                engine.escape_debug()
            ),
        ));
    }
    engines.program()?;
    let own = engines
        .own
        .iter()
        .find(|one| one.known.provider.revision == release);
    for (name, path) in own.iter().flat_map(|one| one.programs()) {
        if !native::is_native(&path)? {
            return Err(Fault::new(
                Word::Unqualified,
                format!("the release's `{name}` is no native program of this machine"),
            ));
        }
    }
    Ok(())
}

/// Sees whether a release does all its work here, and qualifies it for local development on this
/// machine when it does. `say` is told each step. The folder stays, to be looked at.
///
/// # Errors
///
/// What [`make`](crate::make) refuses of a folder; `unqualified` for an engine this command has no
/// procedure for, for a program that is no native one of this machine, and when something was not
/// seen; `tool-missing`; and `changed` when the database that would be emptied is not as it was
/// made. Nothing is qualified then.
pub fn qualify(home: &Home, trial: &Trial, say: &dyn Fn(&str)) -> Result<String, Fault> {
    let engines = Engines::of(home)?;
    let engine = trial.engine.as_str();
    let release = engines.release(engine, trial.release.as_deref())?;
    fits(&engines, engine, release)?;
    let (into, name) = work::vacancy(&trial.folder)?;
    let folder = into.join(name);
    Ledger::of(home).view()?.look(&Sought {
        id: None,
        inputs: "",
        document: "",
        place: Place {
            root: &folder,
            project: None,
        },
    })?;
    work::free(&engines, &into, &folder)?;
    let host = Host::here()?;
    let word: String = ledger::random(LETTERS)?
        .as_bytes()
        .chunks(2)
        .map(letter)
        .collect();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&folder)
        .map_err(Refusal::io("make", &folder))?;
    // From here on something is there, so nothing is a refusal to begin any more.
    let place = Within {
        into: &into,
        folder: &folder,
        release,
        host,
        word,
    };
    place.seen(home, &engines, trial, say).map_err(Fault::begun)
}

/// The folder that was made for a run, and what the run is of.
struct Within<'run> {
    /// The folder above it.
    into: &'run Path,
    /// The folder.
    folder: &'run Path,
    /// The release.
    release: &'run str,
    /// The machine, as it was before.
    host: Host,
    /// The run's own word.
    word: String,
}

impl Within<'_> {
    /// Does all of it, and keeps what was seen in the place of an earlier qualification.
    fn seen(
        self,
        home: &Home,
        engines: &Engines,
        trial: &Trial,
        say: &dyn Fn(&str),
    ) -> Result<String, Fault> {
        let Self {
            into,
            folder,
            release,
            host,
            word,
        } = self;
        let engine = trial.engine.as_str();
        let began = ledger::now();
        say("making a database of its own");
        let database = Database::make(folder, &word)?;
        let mut run = Run {
            engines,
            release,
            root: folder.join(NAME),
            word,
            is_offline: trial.is_offline,
            seen: Vec::new(),
            say,
        };
        let done = run.all(trial, folder, &database);
        let removed = database.remove().map_err(Fault::from);
        let done = done.map_err(|fault| {
            let fault = Fault::told(fault.word(), database.scrubbed(fault.says()), FAILED);
            match &removed {
                Ok(()) => fault,
                Err(left) => fault.and(left.says()),
            }
        })?;
        removed?;
        say("looking at the native tools again");
        let mut tools = run.tools()?;
        // The next project is asked for where nothing says yet which compiler it will select.
        let beside = At {
            folder: into,
            toolchain: native::channel(&tools),
        };
        if tools != done.tools || native::tools(beside)? != tools {
            return Err(unseen(
                "a native tool changed meanwhile, or is another beside the project than in it",
            ));
        }
        let document = engines.document(engine, release);
        if Engines::of(home)?.document(engine, release) != document {
            return Err(unseen("the release changed meanwhile"));
        }
        tools.extend(done.browsers);
        let mut operations = run.seen;
        operations.sort_by_key(|one| OPERATIONS.iter().position(|name| *name == one.operation));
        let its = Qualification {
            schema: SCHEMA.to_owned(),
            scope: SCOPE.to_owned(),
            engine: engine.to_owned(),
            release: release.to_owned(),
            document,
            programs: qualified::programs(engines, release),
            command: engines.choices.program.clone(),
            host,
            tools,
            selection: Selection::of(&run.root, into)?,
            operations,
            probe: done.probe,
            began,
            ended: ledger::now(),
            seal: String::new(),
        };
        {
            // All of it is held again to what is there now, and only then put in the place of another.
            let _held = home.hold()?;
            let starter = trial.starter.as_deref();
            Engines::of(home)?.qualify(its, into, starter)?;
        }
        Ok(format!(
            "{engine} {release} is qualified for local development on this machine, as it is now: by \
         {}. It says nothing of support, or of another machine",
            folder.display()
        ))
    }
}
