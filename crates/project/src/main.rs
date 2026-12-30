//! `ignibyte-project` says which engine a project is of, and records it. It exits 0 with the
//! answer in JSON, or 2 with one word and what to do; then the project is as it was.

use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Arg;
use clap::ArgAction;
use clap::ArgMatches;
use clap::Command;
use clap::value_parser;

use ignibyte_project::Asked;
use ignibyte_project::Known;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Release;
use ignibyte_project::Word;
use ignibyte_project::host;
use ignibyte_project::provider;
use ignibyte_project::publish;
use ignibyte_project::read;
use ignibyte_project::record;
use ignibyte_project::relock;

/// The exit code of a refusal.
const REFUSED: u8 = 2;

fn main() -> ExitCode {
    let matches = match command().try_get_matches() {
        Ok(matches) => matches,
        Err(error) if error.use_stderr() => {
            let said = error.to_string();
            let said = said.strip_prefix("error: ").unwrap_or(&said);
            return refused(&Refusal::new(Word::Usage, said.trim_end()));
        }
        Err(error) => {
            // Nothing is left to say it with, when the terminal is gone.
            let _ = error.print();
            return ExitCode::SUCCESS;
        }
    };
    let done = match matches.subcommand() {
        Some(("provider", given)) => provided(given),
        Some(("record", given)) => recorded(given),
        Some(("relock", given)) => relocked(given),
        Some(("read", given)) => reading(given),
        _ => Err(Refusal::new(Word::Usage, "ask for a command")),
    };
    match done {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(refusal) => refused(&refusal),
    }
}

/// Says why, and gives the code of a refusal.
fn refused(refusal: &Refusal) -> ExitCode {
    eprintln!("ignibyte-project: {refusal}");
    ExitCode::from(REFUSED)
}

/// The command line.
fn command() -> Command {
    let path = |name: &'static str| Arg::new(name).value_parser(value_parser!(PathBuf));
    let several = |name: &'static str| path(name).long(name).action(ArgAction::Append);
    let file = |name: &'static str| {
        Arg::new(name)
            .long(name)
            .value_name("NAME=FILE")
            .action(ArgAction::Append)
            .value_parser(named)
    };
    let engine = Arg::new("engine")
        .long("engine")
        .action(ArgAction::Append)
        .help("The engine you mean; another is refused");
    let root = path("root")
        .long("root")
        .help("The release's folder, to hash a lock that is the release's");
    let target = Arg::new("target")
        .long("target")
        .help("The system and processor the programs are for; this one's if left out");
    let known = several("provider")
        .required(true)
        .help("A release's document; each one you have");
    let folder = path("folder").default_value(".");
    Command::new("ignibyte-project")
        .about("Says which engine a project is of, by which release and on which lock. It runs nothing.")
        .version(env!("CARGO_PKG_VERSION"))
        .subcommand_required(true)
        .subcommand(
            Command::new("provider")
                .about("Makes a release's document from its bytes")
                .arg(path("profile").long("profile").required(true))
                .arg(Arg::new("revision").long("revision").required(true))
                .arg(path("lock").long("lock").required(true))
                .arg(file("build").help("A program of this release, to hash"))
                .arg(target.clone())
                .arg(path("out").long("out").required(true)),
        )
        .subcommand(
            Command::new("record")
                .about("Records a project that an engine has made, once")
                .arg(path("folder").required(true))
                .arg(path("provider").long("provider").required(true).help("The release that made it"))
                .arg(several("known").help("Another release you have, whose marks are looked for too"))
                .arg(engine.clone())
                .arg(root.clone())
                .arg(file("tool").help("A program you would run, to hold to the release"))
                .arg(target.clone()),
        )
        .subcommand(
            Command::new("relock")
                .about("Takes a lock that changed, when the engine's packages in it did not")
                .arg(folder.clone())
                .arg(
                    Arg::new("was")
                        .long("was")
                        .required(true)
                        .help("The SHA-256 of the project's file as you reviewed it"),
                )
                .arg(known.clone())
                .arg(engine.clone())
                .arg(file("tool").help("A program you would run, to hold to the release"))
                .arg(target.clone()),
        )
        .subcommand(
            Command::new("read")
                .about("Finds the project of a folder, and holds it to its release and its lock")
                .arg(folder)
                .arg(known)
                .arg(engine)
                .arg(root)
                .arg(file("tool").help("A program you would run, to hold to the release"))
                .arg(target),
        )
}

/// Reads `NAME=FILE`.
fn named(text: &str) -> Result<(String, PathBuf), String> {
    text.split_once('=')
        .filter(|(name, path)| !name.is_empty() && !path.is_empty())
        .map(|(name, path)| (name.to_owned(), PathBuf::from(path)))
        .ok_or_else(|| "write it as NAME=FILE".to_owned())
}

/// What a command was given, as the library is asked.
struct Given {
    known: Vec<Known>,
    engines: Vec<String>,
    tools: Vec<(String, PathBuf)>,
    root: Option<PathBuf>,
    start: PathBuf,
    target: String,
}

impl Given {
    /// Reads `given`, with the releases of its option `known`.
    fn of(given: &ArgMatches, known: &str) -> Result<Self, Refusal> {
        let all = |name: &str| given.try_get_many::<(String, PathBuf)>(name).ok().flatten();
        Ok(Self {
            known: given
                .get_many::<PathBuf>(known)
                .into_iter()
                .flatten()
                .map(|path| Known::open(path))
                .collect::<Result<_, _>>()?,
            engines: given
                .get_many::<String>("engine")
                .into_iter()
                .flatten()
                .cloned()
                .collect(),
            tools: all("tool").into_iter().flatten().cloned().collect(),
            root: given.try_get_one::<PathBuf>("root").ok().flatten().cloned(),
            start: one(given, "folder")?.clone(),
            target: target(given),
        })
    }

    /// The question.
    fn asked(&self) -> Asked<'_> {
        Asked {
            start: &self.start,
            known: &self.known,
            engines: &self.engines,
            root: self.root.as_deref(),
            tools: &self.tools,
            target: &self.target,
        }
    }
}

/// The path of the argument `name`.
fn one<'given>(given: &'given ArgMatches, name: &str) -> Result<&'given PathBuf, Refusal> {
    given
        .get_one::<PathBuf>(name)
        .ok_or_else(|| Refusal::new(Word::Usage, format!("`{name}` is not given")))
}

/// The target that was given, or this machine's.
fn target(given: &ArgMatches) -> String {
    let given = given.try_get_one::<String>("target").ok().flatten();
    given.cloned().unwrap_or_else(host)
}

/// The text of the argument `name`.
fn text<'given>(given: &'given ArgMatches, name: &str) -> &'given str {
    given.get_one::<String>(name).map_or("", String::as_str)
}

/// `reading` as it is printed.
fn told(reading: &Reading) -> Result<String, Refusal> {
    serde_json::to_string_pretty(reading)
        .map_err(|error| Refusal::new(Word::Malformed, error.to_string()))
}

/// `ignibyte-project provider`.
fn provided(given: &ArgMatches) -> Result<String, Refusal> {
    let builds: Vec<(String, PathBuf)> = given
        .get_many::<(String, PathBuf)>("build")
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let out: &Path = one(given, "out")?;
    let text = provider(&Release {
        profile: one(given, "profile")?,
        revision: text(given, "revision"),
        lock: one(given, "lock")?,
        builds: &builds,
        target: &target(given),
    })?;
    publish(out, &text)?;
    Ok(format!("wrote {}", out.display()))
}

/// `ignibyte-project record`.
fn recorded(given: &ArgMatches) -> Result<String, Refusal> {
    let chosen = Known::open(one(given, "provider")?)?;
    told(&record(&Given::of(given, "known")?.asked(), &chosen)?)
}

/// `ignibyte-project relock`.
fn relocked(given: &ArgMatches) -> Result<String, Refusal> {
    let (reading, is_new) = relock(&Given::of(given, "provider")?.asked(), text(given, "was"))?;
    if !is_new {
        eprintln!("ignibyte-project: the lock is the recorded one; nothing was written");
    }
    told(&reading)
}

/// `ignibyte-project read`.
fn reading(given: &ArgMatches) -> Result<String, Refusal> {
    told(&read(&Given::of(given, "provider")?.asked())?)
}
