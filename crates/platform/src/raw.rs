//! The hidden word `adapter`: this program as the Rust engine's adapter. A request that this
//! command began is answered at once. One of another program's is kept and held as any other is,
//! and refused in the protocol's own words.

use std::fs;
use std::io;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ignibyte_adapter::ENGINE;
use ignibyte_adapter::Question;
use ignibyte_adapter::Reason;
use ignibyte_adapter::Response;
use ignibyte_adapter::Word;
use ignibyte_adapter::answer;
use ignibyte_adapter::given;
use ignibyte_adapter::refused;
use ignibyte_adapter::tell;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use serde_json::Map;
use serde_json::Value;

use crate::ask::Answer;
use crate::engines::Engines;
use crate::fault::Fault;
use crate::home::Home;
use crate::ledger;
use crate::ledger::Answered;
use crate::ledger::BY_ANSWER;
use crate::ledger::Begun;
use crate::ledger::Entry;
use crate::ledger::Given;
use crate::ledger::Ledger;
use crate::ledger::Place;
use crate::ledger::Sought;
use crate::ledger::Turn;
use crate::ledger::core;
use crate::ledger::core::Outcome;
use crate::work;

/// The exit code of a call with no answer to give.
const REFUSED: u8 = 2;

/// The exit code of what was begun and is not known to be done.
const FAILED: u8 = 1;

/// What a raw request comes to.
enum Comes {
    /// An answer that was made now.
    Now(Box<Response>),
    /// One that was given before, as it was, with its exit.
    Before(String, u8),
}

/// Why there is no answer, or one that refuses.
enum Not {
    /// An answer in the protocol's words.
    Refused(Refusal),
    /// None at all, for the caller must not take this for what came of its request.
    Mine(Refusal),
}

impl From<Refusal> for Not {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// Answers the one request on the standard input by the releases in the folder `prefix`, and gives
/// the code to end with. `begun` is what this command keeps it as, when it asked: then the request
/// is taken once, and one that cannot be has no answer.
#[must_use]
pub fn serve(prefix: &Path, begun: Option<Given<'_>>) -> ExitCode {
    let bytes = match given() {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("ignibyte: cannot read the request: {error}");
            return ExitCode::from(REFUSED);
        }
    };
    match taken(prefix, &bytes, begun) {
        Ok(Comes::Now(response)) => tell(&response),
        Ok(Comes::Before(text, exit)) => match writeln!(io::stdout(), "{}", text.trim_end()) {
            Ok(()) => ExitCode::from(exit),
            Err(error) => {
                eprintln!("ignibyte: cannot give the answer: {error}");
                ExitCode::FAILURE
            }
        },
        Err(Not::Refused(refusal)) => tell(&refused(&bytes, refusal)),
        Err(Not::Mine(refusal)) => {
            eprintln!("ignibyte: {refusal}");
            ExitCode::from(REFUSED)
        }
    }
}

/// `fault` in a word of the protocol's.
fn spoken(fault: &Fault) -> Refusal {
    let word = match fault.word() {
        "busy" | "unsettled" => Its::Busy,
        "id-taken" | "usage" => Its::Usage,
        "unqualified" => Its::ProviderMissing,
        "malformed" => Its::Malformed,
        "changed" => Its::Changed,
        _ => Its::Unreadable,
    };
    Refusal::new(word, fault.says())
}

/// Answers the request `bytes`.
fn taken(prefix: &Path, bytes: &[u8], begun: Option<Given<'_>>) -> Result<Comes, Not> {
    let now = || Ok(Comes::Now(Box::new(answer(prefix, bytes))));
    // What is wrong in itself is refused by the answer, and nothing is kept of it.
    let Ok(question) = Question::of(bytes) else {
        return now();
    };
    if !question.may_write {
        return now();
    }
    let home = Home::of(prefix)?;
    let fields: Map<String, Value> = serde_json::from_slice(bytes).unwrap_or_default();
    let inputs = ledger::inputs(&fields);
    if let Some(given) = begun {
        let taken = Ledger::of(&home).take(given, Some(&question.id), &inputs);
        return taken.map_err(Not::Mine).and_then(|()| now());
    }
    // Another engine is refused by the answer.
    if question.engine.as_deref() != Some(ENGINE) {
        return now();
    }
    let engines = Engines::of(&home)?;
    let its = if question.operation == "create" {
        new(&home, &engines, &question, inputs).map_err(|fault| spoken(&fault))?
    } else {
        let start = question.project.as_deref().unwrap_or(Path::new("/"));
        let reading = engines.project(start, Some(ENGINE), /* is_locked */ false)?;
        work::begun(question.id, &question.operation, inputs, &reading)
    };
    let operation = its.operation.clone();
    let line = match Ledger::of(&home)
        .begin(its)
        .map_err(|fault| spoken(&fault))?
    {
        Turn::Began(line) => line,
        Turn::Before(entry) => return again(&engines, &entry),
    };
    line.start()?;
    let mut response = answer(prefix, bytes);
    // It was carried out by then, so an answer that cannot be read again refuses nothing.
    let read = serde_json::to_string_pretty(&response)
        .map_err(|error| error.to_string())
        .and_then(|text| Ok((Answer::kept(&text)?.ended(&operation), text)));
    let (ended, text, mut open) = match read {
        Ok((ended, text)) => {
            let is_open = core::outcome(ended) == Outcome::Uncertain;
            let says = is_open.then(|| work::unproven().says().to_owned());
            (ended, text, says)
        }
        Err(why) => (
            work::UNKNOWN,
            String::new(),
            Some(format!("the answer does not hold: {why}")),
        ),
    };
    let its = Answered {
        text,
        exit: if open.is_some() {
            FAILED
        } else {
            response.exit()
        },
        project: response.project.as_ref().map(|its| its.id.clone()),
        ..Answered::default()
    };
    if let Err(why) = line.answer(its, ended) {
        open = Some(format!("the answer could not be kept: {why}"));
    }
    if let Some(says) = open {
        let until = format!("`{}` is open until it is settled", line.id.escape_debug());
        if let Some(why) = &mut response.error {
            why.says = format!("{}; {until}", why.says);
        } else {
            // What nobody knows is no success, whatever the answer says.
            response.ok = false;
            response.error = Some(Reason {
                word: Word::Failed.as_str(),
                says: format!("{says}; {until}"),
            });
        }
    }
    Ok(Comes::Now(Box::new(response)))
}

/// What is kept of the request `question` for a new project, by a release that is qualified.
fn new(
    home: &Home,
    engines: &Engines,
    question: &Question,
    inputs: String,
) -> Result<Begun, Fault> {
    let into = question.into.as_deref().unwrap_or(Path::new("/"));
    let into = fs::canonicalize(into).unwrap_or_else(|_| into.to_owned());
    let root = into.join(question.name.as_deref().unwrap_or_default());
    let release = question.release.as_deref().unwrap_or_default();
    let document = engines.document(ENGINE, release);
    let before = Ledger::of(home).view()?.look(&Sought {
        id: Some(&question.id),
        inputs: &inputs,
        document: &document,
        place: Place {
            root: &root,
            project: None,
        },
    })?;
    if before.is_none() {
        engines.qualified(ENGINE, release, &into, question.starter.as_deref())?;
    }
    Ok(Begun {
        id: question.id.clone(),
        operation: question.operation.clone(),
        root,
        engine: ENGINE.to_owned(),
        release: release.to_owned(),
        document,
        inputs,
        ..Begun::default()
    })
}

/// What was answered to the request `entry` before, or that its id is spent.
fn again(engines: &Engines, entry: &Entry) -> Result<Comes, Not> {
    work::again(engines, entry).map_err(|fault| spoken(&fault))?;
    let by_answer = entry.settled.as_ref().is_none_or(|one| one.by == BY_ANSWER);
    if let Some(its) = entry
        .answered
        .as_ref()
        .filter(|one| by_answer && !one.text.is_empty())
    {
        return Ok(Comes::Before(its.text.clone(), its.exit));
    }
    Err(Refusal::new(
        Its::Usage,
        format!(
            "`{}` was settled as {}, and its id is spent; give a new request an id of its own",
            entry.begun.id.escape_debug(),
            entry.outcome().as_str()
        ),
    )
    .into())
}
