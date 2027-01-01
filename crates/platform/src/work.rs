//! What is asked of the engine a project is of: a new one, a portable word, the release's own
//! words, and a lock that changed.

use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::process::Command;

use ignibyte_adapter::ENGINE;
use ignibyte_pair::files;
use ignibyte_pair::files::There;
use ignibyte_pair::here;
use ignibyte_pair::resolve;
use ignibyte_project::Asked;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::host;
use ignibyte_project::sha256;
use serde_json::Map;
use serde_json::Value;

use crate::ask;
use crate::ask::Answer;
use crate::ask::Identity;
use crate::engines::Adapter;
use crate::engines::Engines;
use crate::fault::Fault;
use crate::fault::Word;
use crate::fault::usage;
use crate::home::Home;
use crate::ledger;
use crate::ledger::Answered;
use crate::ledger::Begun;
use crate::ledger::Entry;
use crate::ledger::Given;
use crate::ledger::Ledger;
use crate::ledger::Line;
use crate::ledger::Place;
use crate::ledger::Sought;
use crate::ledger::Turn;
use crate::ledger::core;
use crate::ledger::core::Ended;
use crate::ledger::core::Outcome;
use crate::ledger::core::Programs;
use crate::ledger::core::Said;
use crate::paths;
use crate::said;
use crate::said::Told;

/// The exit code of what was begun and is not as it was asked for.
const FAILED: u8 = 1;

/// The release's program that answers its own words.
const GENERATOR: &str = "ignibyte";

/// What stands beside a request that may write, and is no part of what is asked for.
#[derive(Debug, Clone, Default)]
pub struct Caller {
    /// The caller's own id for it. One is drawn when it is left out.
    pub id: Option<String>,
    /// Who asked, by their own word: an agent's supplier, say. Nothing is chosen by it.
    pub asked_by: Option<String>,
}

/// A project to make.
#[derive(Debug, Default)]
pub struct New {
    /// Its folder, which is not there.
    pub folder: PathBuf,
    /// Its engine.
    pub engine: String,
    /// The release, by its commit, in place of the chosen one.
    pub release: Option<String>,
    /// A checkout of the starter, in place of the download.
    pub starter: Option<PathBuf>,
    /// Whether no network is to be used.
    pub is_offline: bool,
    /// Who asks, and by what id.
    pub caller: Caller,
}

/// A portable word, by the protocol's own name of its operation, and what it is given.
#[derive(Debug, Default)]
pub struct Task {
    /// The operation.
    pub operation: &'static str,
    /// The engine that is meant, when it is said.
    pub engine: Option<String>,
    /// The words given to the release, for an operation that takes them.
    pub arguments: Option<Vec<String>>,
    /// Whether nothing is to be written.
    pub is_preview: bool,
    /// Whether no network is to be used.
    pub is_offline: bool,
    /// Who asks, and by what id.
    pub caller: Caller,
}

/// Refuses `answer` when it tells of another project than `reading`, by any part of who that is,
/// and when it was done and tells of none.
fn held(answer: &Answer, reading: &Reading) -> Result<(), Fault> {
    let is_its = answer
        .project
        .as_ref()
        .map_or(!answer.ok, |its| *its == Identity::of(reading));
    if is_its {
        return Ok(());
    }
    Err(Fault::told(
        Word::Failed.as_str(),
        format!(
            "the adapter of `{}` did not answer of the project at {} as it is recorded; look at \
             what it wrote",
            reading.engine,
            reading.root.display()
        ),
        FAILED,
    ))
}

/// Holds the new project at `root` to its own record: it is one of the release `release` of
/// `engine`, with its lock, whatever the adapter said.
fn made(engines: &Engines, root: &Path, engine: &str, release: &str) -> Result<Reading, Fault> {
    let unrecorded = |why: String| {
        Fault::told(
            ignibyte_adapter::Word::UnrecordedAfter.as_str(),
            format!(
                "the adapter of `{engine}` says that it made {}, and {why}; look at what it wrote",
                root.display()
            ),
            FAILED,
        )
    };
    let reading = engines
        .project(root, Some(engine), /* is_locked */ true)
        .map_err(|refusal| unrecorded(format!("its record is refused: {refusal}")))?;
    if reading.root == root && reading.revision == release {
        return Ok(reading);
    }
    Err(unrecorded(format!(
        "{} is recorded, with {}",
        reading.root.display(),
        reading.revision
    )))
}

/// Refuses the folder `into` inside a project of any engine, sound or not.
fn outside(engines: &Engines, into: &Path) -> Result<(), Refusal> {
    let refusal = match engines.project(into, None, /* is_locked */ false) {
        Ok(reading) => {
            return Err(Refusal::new(
                Its::Ambiguous,
                format!(
                    "{} is in the project {}; make the new one beside it",
                    into.display(),
                    reading.root.display()
                ),
            ));
        }
        Err(refusal) => refusal,
    };
    match refusal.word() {
        Its::NoProject => Ok(()),
        Its::Unrecorded => Err(Refusal::new(
            Its::Ambiguous,
            format!(
                "{} is in a project; make the new one beside it",
                into.display()
            ),
        )),
        _ => Err(refusal),
    }
}

/// What is known of a request whose answer does not count.
pub(crate) const UNKNOWN: Ended = Ended {
    said: None,
    programs: Programs::Unnamed,
};

/// What to do when nobody knows what came of the request `id`.
fn reconcile(id: &str) -> String {
    format!(
        "`ignibyte reconcile` has it as `{}`, and nothing more is started there until it is \
         settled",
        id.escape_debug()
    )
}

/// The fault of the request `id`, which was handed on and whose answer could not be kept, for `why`.
fn unkept(id: &str, why: &Refusal) -> Fault {
    Fault::told(
        why.word().as_str(),
        format!("it was asked for, and its answer could not be kept: {why}"),
        FAILED,
    )
    .and(&reconcile(id))
}

/// Carries out the `request` that `begun` tells of, by `adapter`, unless it was before: then what
/// came of it is told, and nothing is started. `held` holds an answer to what is on the disk.
fn once(
    home: &Home,
    begun: Begun,
    adapter: &Adapter,
    request: &Map<String, Value>,
    held: impl FnOnce(&Answer) -> Result<(), Fault>,
) -> Result<Told, Fault> {
    let operation = begun.operation.clone();
    let line = match Ledger::of(home).begin(begun)? {
        Turn::Began(line) => line,
        Turn::Before(entry) => return again(&Engines::of(home)?, &entry),
    };
    // It was handed on by then, so none of what refuses its answer is a refusal to begin.
    let doubted = |text: String, fault: Fault| {
        let fault = fault.begun();
        let its = Answered {
            text,
            word: Some(fault.word().to_owned()),
            says: Some(fault.says().to_owned()),
            exit: fault.exit(),
            ..Answered::default()
        };
        match line.answer(its, UNKNOWN) {
            Ok(_) => fault.and(&reconcile(&line.id)),
            Err(why) => unkept(&line.id, &why),
        }
    };
    let answer = match ask::ask(adapter, request, Some(&line)) {
        Ok(answer) => answer,
        Err(silent) if silent.is_started => return Err(doubted(silent.text, *silent.fault)),
        Err(silent) => {
            let kept = line.refused(&silent.fault);
            return Err(kept.map_or_else(|why| unkept(&line.id, &why), |()| *silent.fault));
        }
    };
    if let Err(fault) = held(&answer) {
        return Err(doubted(answer.text, fault));
    }
    let ended = answer.ended(&operation);
    let is_known = core::outcome(ended) != Outcome::Uncertain;
    let its = Answered {
        text: answer.text.clone(),
        exit: if is_known { answer.exit() } else { FAILED },
        project: answer.project.as_ref().map(|its| its.id.clone()),
        ..Answered::default()
    };
    line.answer(its, ended)
        .map_err(|why| unkept(&line.id, &why))?;
    let is_ok = answer.ok;
    let mut told = Told::of(answer);
    if !is_known {
        let fault = told.fault.take().unwrap_or_else(unproven);
        told.fault = Some(fault.begun().and(&reconcile(&line.id)));
        if is_ok {
            // One that says that it was done is told to nobody while nobody knows it: a program is
            // given what is kept instead, and a person the fault alone.
            let id = line.id.clone();
            // This call holds it no more, so that what still runs is another's.
            drop(line);
            let ledger = Ledger::of(home);
            let entry = ledger.view().and_then(|view| view.find(&id));
            let entry = entry.map_err(|why| unkept(&id, &why))?;
            told.text = entry.map_or_else(String::new, |one| format!("{:#}", said::kept(&one)));
            told.summary = String::new();
        }
    }
    Ok(told)
}

/// The fault of an answer that says that it was done, of a program that did not end by itself.
pub(crate) fn unproven() -> Fault {
    Fault::told(
        Word::Failed.as_str(),
        "the answer says that it was done, and a program that it started did not end by itself",
        FAILED,
    )
}

/// What came of the request `entry` when it was asked before, once the project that a new one made
/// is not another by now.
pub(crate) fn again(engines: &Engines, entry: &Entry) -> Result<Told, Fault> {
    let root = &entry.begun.root;
    // A call may end between its answer and the settlement, and the answer says it too.
    let settled = entry.settled.as_ref().and_then(|one| one.project.as_ref());
    let answered = entry.answered.as_ref().and_then(|one| one.project.as_ref());
    let made = settled.or(answered);
    let is_new = entry.begun.operation == "create";
    if let Some(made) = made.filter(|_| is_new)
        && let Ok(now) = engines.project(root, None, /* is_locked */ false)
        && now.root == *root
        && now.id != *made
    {
        return Err(Refusal::new(
            Its::Changed,
            format!(
                "`{}` made the project {made} at {}, and another is there now, {}; nothing was \
                 started, so give a new request an id of its own",
                entry.begun.id.escape_debug(),
                root.display(),
                now.id
            ),
        )
        .into());
    }
    Ok(Told::again(entry))
}

/// Makes the project `new` by the release that is chosen for its engine, or by the one it names,
/// which is qualified here as it is now.
///
/// # Errors
///
/// `provider-missing` when no release of the engine is there, `ambiguous` inside a project,
/// `unsafe-path` inside the installation, `exists`, `unqualified`, `unsettled` and `id-taken`,
/// `unrecorded-after` when the project that was made has no record that holds, and what
/// [`work`] refuses.
pub fn make(home: &Home, new: &New) -> Result<Told, Fault> {
    let engines = Engines::of(home)?;
    let engine = new.engine.as_str();
    let release = engines.release(engine, new.release.as_deref())?;
    let adapter = engines.adapter(engine, release)?;
    let (into, name) = vacancy(&new.folder)?;
    let root = into.join(&name);
    let mut fields = Map::new();
    fields.insert("engine".to_owned(), engine.into());
    fields.insert("release".to_owned(), release.into());
    fields.insert("into".to_owned(), paths::text(&into)?.into());
    fields.insert("name".to_owned(), paths::text(Path::new(&name))?.into());
    if let Some(starter) = &new.starter {
        let starter = fs::canonicalize(starter).map_err(Refusal::io("find", starter))?;
        fields.insert("starter".to_owned(), paths::text(&starter)?.into());
    }
    if new.is_offline {
        fields.insert("offline".to_owned(), true.into());
    }
    let id = ledger::id(new.caller.id.as_deref())?;
    let request = ask::request(&id, "create", fields);
    let inputs = ledger::inputs(&request);
    let document = engines.document(engine, release);
    let sought = Sought {
        id: new.caller.id.as_deref(),
        inputs: &inputs,
        document: &document,
        place: Place {
            root: &root,
            project: None,
        },
    };
    // Before the folder is looked at: of a request that was done, it is there.
    let before = Ledger::of(home).view()?.look(&sought)?;
    if let Some(before) = before {
        return again(&engines, &before);
    }
    free(&engines, &into, &root)?;
    let starter = request.get("starter").and_then(Value::as_str);
    let qualified = engines.qualified(engine, release, &into, starter.map(Path::new))?;
    let begun = Begun {
        id,
        operation: "create".to_owned(),
        root: root.clone(),
        engine: engine.to_owned(),
        release: release.to_owned(),
        document,
        inputs,
        asked_by: asked_by(&new.caller)?,
        ..Begun::default()
    };
    once(home, begun, &adapter, &request, |answer| {
        // One that was refused tells of no project, unless it is there.
        if answer.ok || answer.project.is_some() {
            held(answer, &made(&engines, &root, engine, release)?)?;
        }
        if answer.ok {
            qualified.selects(&root)?;
        }
        Ok(())
    })
}

/// Who asks, once it is a text that can be kept.
fn asked_by(caller: &Caller) -> Result<Option<String>, Fault> {
    if let Some(name) = &caller.asked_by {
        ledger::name("--asked-by", name)?;
    }
    Ok(caller.asked_by.clone())
}

/// The folder that the new one `folder` is made in, with no link in it, and its name there.
pub(crate) fn vacancy(folder: &Path) -> Result<(PathBuf, OsString), Fault> {
    let whole = path::absolute(folder).map_err(Refusal::io("find", folder))?;
    let (Some(above), Some(name)) = (whole.parent(), whole.file_name()) else {
        return Err(usage(format!("{} names no new folder", whole.display())));
    };
    let into = fs::canonicalize(above).map_err(Refusal::io("find", above))?;
    Ok((into, name.to_owned()))
}

/// Refuses the new folder `root` in `into` when something is there, in the installation, and in a
/// project.
pub(crate) fn free(engines: &Engines, into: &Path, root: &Path) -> Result<(), Refusal> {
    if files::there(root)? != There::Nothing {
        return Err(Refusal::new(
            Its::Exists,
            format!(
                "{} is there, and is not written over; choose another name",
                root.display()
            ),
        ));
    }
    if into.starts_with(engines.home.path()) {
        return Err(Refusal::new(
            Its::UnsafePath,
            format!(
                "{} is in the installation itself; make the project somewhere else",
                into.display()
            ),
        ));
    }
    outside(engines, into)
}

/// Does `task` in the project this is started in, by the release it is recorded with.
///
/// # Errors
///
/// What `ignibyte_project::read` refuses, `adapter-missing`, `adapter-differs`, `unsettled`,
/// `id-taken`, and `failed` when the adapter gave no answer. What it answered is no error here.
pub fn work(home: &Home, task: &Task) -> Result<Told, Fault> {
    let engines = Engines::of(home)?;
    let start = here()?;
    let reading = engines.project(&start, task.engine.as_deref(), /* is_locked */ false)?;
    let mut fields = Map::new();
    if let Some(arguments) = &task.arguments {
        fields.insert("arguments".to_owned(), arguments.clone().into());
    }
    if task.is_preview {
        fields.insert("preview".to_owned(), true.into());
    }
    if task.is_offline {
        fields.insert("offline".to_owned(), true.into());
    }
    let fields = of(&reading, fields)?;
    let words = task.arguments.as_deref().unwrap_or_default();
    let id = ledger::id(task.caller.id.as_deref())?;
    let request = ask::request(&id, task.operation, fields);
    if !ignibyte_adapter::writes(task.operation, words, task.is_preview) {
        let reading = engines.project(&start, task.engine.as_deref(), /* is_locked */ true)?;
        return asked(&engines, &reading, &request).map(Told::of);
    }
    let inputs = ledger::inputs(&request);
    // Before the lock is: what was asked for before may have changed it.
    let before = Ledger::of(home).view()?.look(&Sought {
        id: task.caller.id.as_deref(),
        inputs: &inputs,
        document: &reading.document,
        place: Place::of(&reading),
    })?;
    if let Some(before) = before {
        return again(&engines, &before);
    }
    let reading = engines.project(&start, task.engine.as_deref(), /* is_locked */ true)?;
    let adapter = engines.adapter(&reading.engine, &reading.revision)?;
    let begun = Begun {
        asked_by: asked_by(&task.caller)?,
        ..begun(id, task.operation, inputs, &reading)
    };
    once(home, begun, &adapter, &request, |answer| {
        held(answer, &reading)
    })
}

/// What is kept of the request `id` for `operation` with `inputs`, in the project `reading`.
pub(crate) fn begun(id: String, operation: &str, inputs: String, reading: &Reading) -> Begun {
    Begun {
        id,
        operation: operation.to_owned(),
        root: reading.root.clone(),
        project: Some(reading.id.clone()),
        engine: reading.engine.clone(),
        release: reading.revision.clone(),
        document: reading.document.clone(),
        inputs,
        ..Begun::default()
    }
}

/// `fields`, of a request for the project `reading`.
fn of(reading: &Reading, mut fields: Map<String, Value>) -> Result<Map<String, Value>, Fault> {
    fields.insert("engine".to_owned(), reading.engine.as_str().into());
    fields.insert("project".to_owned(), paths::text(&reading.root)?.into());
    Ok(fields)
}

/// Asks the adapter of the project `reading` the `request`, which writes nothing.
fn asked(
    engines: &Engines,
    reading: &Reading,
    request: &Map<String, Value>,
) -> Result<Answer, Fault> {
    let adapter = engines.adapter(&reading.engine, &reading.revision)?;
    let answer = ask::ask(&adapter, request, None).map_err(|silent| *silent.fault)?;
    held(&answer, reading)?;
    Ok(answer)
}

/// Asks the adapter of the project `reading` what there is, with `fields`.
pub(crate) fn discovered(
    engines: &Engines,
    reading: &Reading,
    fields: Map<String, Value>,
) -> Result<Answer, Fault> {
    let request = ask::request(&ledger::id(None)?, "discover", of(reading, fields)?);
    asked(engines, reading, &request)
}

/// Becomes the answer of the app in this folder to a client's hook, `guard` or `after`. The app is
/// recognized as for any other word, by the marks of every engine there is here, and then held as
/// `ignibyte-pair` holds it. Comes back with why the call is refused, or with nothing after
/// `after`, which has no one to refuse.
#[must_use = "it comes back only with why nothing was started"]
pub fn hook(home: &Home, event: &str) -> Option<Fault> {
    let refusal = match hooked(home) {
        Ok(()) => ignibyte_pair::hook(&home.releases(), event).map(Fault::from),
        Err(fault) => Some(fault),
    };
    refusal.filter(|_| event != "after")
}

/// Refuses the hook of what is not an app of the Rust engine alone.
fn hooked(home: &Home) -> Result<(), Fault> {
    let reading = Engines::of(home)?.project(&here()?, None, /* is_locked */ false)?;
    if reading.engine == ENGINE {
        return Ok(());
    }
    Err(Refusal::new(
        Its::EngineDiffers,
        format!(
            "{} is a project of `{}`, and these hooks are of `{ENGINE}`",
            reading.root.display(),
            reading.engine
        ),
    )
    .into())
}

/// Runs the program of the release that the project in this folder is recorded with, given
/// `arguments` as they are, and gives its exit. What only reads, and a client's hook, this
/// program becomes, and then it comes back with why nothing was started alone.
///
/// # Errors
///
/// Why nothing was started, and `unsettled` when nobody knows what came of it.
pub fn pass(home: &Home, arguments: &[OsString]) -> Result<u8, Fault> {
    if let [word, event] = arguments
        && word == "wf"
        && let Some(event) = ["guard", "after"].into_iter().find(|one| event == one)
    {
        return hook(home, event).map_or(Ok(0), Err);
    }
    let engines = Engines::of(home)?;
    let reading = engines.project(&here()?, None, /* is_locked */ false)?;
    if reading.engine != ENGINE {
        let word = arguments.first().map(|word| word.to_string_lossy());
        return Err(usage(format!(
            "`{}` is no word of this command, and {} is a project of `{}`, which is worked on by \
             `build`, `check`, `scaffold` and `flow`",
            word.unwrap_or_default().escape_debug(),
            reading.root.display(),
            reading.engine
        )));
    }
    // It is held until its program is over, so the release is not removed meanwhile.
    let pair = resolve(&home.releases(), &reading.root, None, Some(ENGINE))?;
    if is_read(arguments) {
        return Err(pair.run(GENERATOR, arguments).into());
    }
    let begun = begun(
        ledger::id(None)?,
        PASS,
        handed(&reading, arguments),
        &reading,
    );
    match Ledger::of(home).begin(begun)? {
        Turn::Began(line) => carried(home, &line, arguments),
        // Its id was drawn just now.
        Turn::Before(entry) => Err(Told::again(&entry)
            .fault
            .unwrap_or_else(|| usage("the id drawn for it was drawn before; ask again"))),
    }
}

/// What a word handed to the release is called where it is kept.
const PASS: &str = "pass";

/// Whether the release only reads when it is given `arguments`. A word that is not known for it
/// may write.
fn is_read(arguments: &[OsString]) -> bool {
    // After `--` a flag would be a name.
    let words: Vec<&str> = arguments
        .iter()
        .map(|word| word.to_str().unwrap_or_default())
        .take_while(|word| *word != "--")
        .collect();
    let has = |flag: &str| words.contains(&flag);
    if has("--help") || has("-h") {
        return true;
    }
    match words.as_slice() {
        ["find" | "trace" | "handwritten" | "help", ..] | ["wf", "status" | "wall", ..] => true,
        ["surface", ..] | ["wiki", "revise", ..] => has("--check"),
        ["regenerate", ..] => has("--check") || has("--dry-run"),
        [word, ..] if word.starts_with("make:") => has("--dry-run"),
        _ => false,
    }
}

/// The SHA-256 of `arguments` handed to the release of the project `reading`.
fn handed(reading: &Reading, arguments: &[OsString]) -> String {
    let mut bytes = Vec::new();
    for part in [PASS, &reading.id, &reading.revision, &reading.document] {
        bytes.extend_from_slice(part.as_bytes());
        bytes.push(0);
    }
    for argument in arguments {
        bytes.extend_from_slice(argument.as_bytes());
        bytes.push(0);
    }
    sha256(&bytes)
}

/// Starts the release's program with `arguments`, which `line` keeps, waits for it, and gives its
/// exit.
fn carried(home: &Home, line: &Line, arguments: &[OsString]) -> Result<u8, Fault> {
    line.start()?;
    let command = home.command();
    let child = Command::new(&command)
        .args(["carry", "--begun", &line.key])
        .args(["--parent", &process::id().to_string(), "--"])
        .args(arguments)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            let fault = Fault::from(Refusal::io("start", &command)(error));
            let kept = line.refused(&fault);
            return Err(kept.map_or_else(|why| unkept(&line.id, &why), |()| fault));
        }
    };
    // It runs by then, so what cannot be learned of it is known by nobody.
    let unknown = |why: Refusal| Fault::from(why).begun().and(&reconcile(&line.id));
    let waited = child.wait().map_err(Refusal::io("wait for", &command));
    let status = waited.map_err(unknown)?;
    // The program that took it is the release's by then. With none nothing was started, and with
    // another this one's exit says nothing.
    let taker = line.taker().map_err(unknown)?;
    // A shell tells of a signal by a code above this one.
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    let ended = code.filter(|code| *code <= 128);
    let its = Answered {
        exit: code.unwrap_or(FAILED),
        ..Answered::default()
    };
    let said = match taker {
        None => Some(Said::Untouched),
        Some(by) if by != child.id() => None,
        Some(_) if ended == Some(0) => Some(Said::Done),
        Some(_) => Some(Said::Failed),
    };
    let programs = match (taker, ended) {
        (None, _) => Programs::Unnamed,
        (Some(_), Some(_)) => Programs::Ended,
        (Some(_), None) => Programs::Cut,
    };
    let outcome = line.answer(its, Ended { said, programs });
    match outcome.map_err(|why| unkept(&line.id, &why))? {
        Outcome::Uncertain => Err(Fault::told(
            Word::Failed.as_str(),
            format!("the release's program ended with {status}"),
            FAILED,
        )
        .and(&reconcile(&line.id))),
        _ => Ok(code.unwrap_or(FAILED)),
    }
}

/// Becomes the release's program with `arguments`, for the command that keeps the request
/// `given` and waits for it. Comes back only with why nothing was started.
#[must_use = "it comes back only with why nothing was started"]
pub fn carry(home: &Home, given: Given<'_>, arguments: &[OsString]) -> Fault {
    let run = || -> Result<Refusal, Fault> {
        let engines = Engines::of(home)?;
        let reading = engines.project(&here()?, None, /* is_locked */ false)?;
        let inputs = handed(&reading, arguments);
        // One signal to the command ends its program too, as when they were one.
        #[cfg(target_os = "linux")]
        rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::TERM))
            .map_err(|error| Refusal::io("follow", &home.command())(error.into()))?;
        let pair = resolve(&home.releases(), &reading.root, None, Some(ENGINE))?;
        Ledger::of(home).take(given, None, &inputs)?;
        Ok(pair.run(GENERATOR, arguments))
    };
    run().map_or_else(|fault| fault, Fault::from)
}

/// Takes the lock there is now for the project this is started in, whose record was reviewed as
/// `was`, the SHA-256 of its file. Says what is so now.
///
/// # Errors
///
/// What `ignibyte_project::relock` refuses, a release that is not sound, `busy` and `unsettled`.
pub fn relock(home: &Home, was: &str) -> Result<String, Fault> {
    let engines = Engines::of(home)?;
    let reading = engines.project(&here()?, None, /* is_locked */ false)?;
    engines.sound(&reading.engine, &reading.revision)?;
    Ledger::of(home).view()?.look(&Sought {
        id: None,
        inputs: "",
        document: &reading.document,
        place: Place::of(&reading),
    })?;
    let known = engines.known();
    let asked = Asked {
        start: &reading.root,
        known: &known,
        engines: &[],
        root: None,
        tools: &[],
        target: &host(),
    };
    let (now, is_new) = ignibyte_project::relock(&asked, was)?;
    Ok(if is_new {
        format!(
            "the lock {} is recorded; commit `.ignibyte/project.json` with it",
            now.lock.sha256
        )
    } else {
        "the lock is the recorded one; nothing was written".to_owned()
    })
}
