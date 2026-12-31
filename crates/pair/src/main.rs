//! `ignibyte-pair` installs releases side by side and runs a program of exactly one. It exits 2
//! with one word and what to do when it refuses, and then nothing was started; else its exit
//! is that of the program it became.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Arg;
use clap::ArgAction;
use clap::ArgGroup;
use clap::ArgMatches;
use clap::Command;
use clap::value_parser;
use ignibyte_pair::Pair;
use ignibyte_pair::Prefix;
use ignibyte_pair::Release;
use ignibyte_pair::here;
use ignibyte_pair::hooked;
use ignibyte_pair::install;
use ignibyte_pair::remove;
use ignibyte_pair::resolve;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use serde::Serialize;

/// The exit code of a refusal.
const REFUSED: u8 = 2;

/// The program that is run when none is named.
const GENERATOR: &str = "ignibyte";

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
        Some(("install", given)) => installed(given),
        Some(("list", given)) => listed(given),
        Some(("where", given)) => resolved(given).and_then(|pair| found(&pair)),
        Some(("run", given)) => Err(started(given)),
        Some(("hook", given)) => match asked(given) {
            Some(refusal) => Err(refusal),
            None => return ExitCode::SUCCESS,
        },
        Some(("remove", given)) => removed(given),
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
    eprintln!("ignibyte-pair: {refusal}");
    ExitCode::from(REFUSED)
}

/// The command line.
fn command() -> Command {
    let path = |name: &'static str| {
        Arg::new(name)
            .long(name)
            .value_parser(value_parser!(PathBuf))
    };
    let prefix = path("prefix")
        .required(true)
        .help("The folder of the releases. There is no other, and no default");
    let release = Arg::new("release")
        .long("release")
        .value_name("COMMIT")
        .help("The release, by its whole commit");
    let engine = Arg::new("engine")
        .long("engine")
        .help("The engine you mean; another is refused");
    let chosen = |command: Command| {
        command
            .arg(prefix.clone())
            .arg(path("project").help("A folder of a project: the release is the recorded one"))
            .arg(release.clone())
            .group(
                ArgGroup::new("choice")
                    .args(["project", "release"])
                    .required(true),
            )
            .arg(engine.clone())
    };
    Command::new("ignibyte-pair")
        .about("Runs the programs of one exact release, whatever PATH holds.")
        .version(env!("CARGO_PKG_VERSION"))
        .subcommand_required(true)
        .subcommand(
            Command::new("install")
                .about("Puts a release in its own folder, beside any other")
                .arg(prefix.clone())
                .arg(
                    path("provider")
                        .required(true)
                        .help("The release's document"),
                )
                .arg(
                    Arg::new("tool")
                        .long("tool")
                        .value_name("NAME=FILE")
                        .action(ArgAction::Append)
                        .value_parser(named)
                        .help("A program of the release; each one it has"),
                ),
        )
        .subcommand(
            Command::new("list")
                .about("Says which releases are there, and whether each is whole")
                .arg(prefix.clone()),
        )
        .subcommand(chosen(
            Command::new("where").about("Proves the programs of a release, and says where each is"),
        ))
        .subcommand(
            chosen(Command::new("run").about("Proves the programs of a release, and becomes one"))
                .arg(
                    Arg::new("program")
                        .long("program")
                        .default_value(GENERATOR)
                        .help("Which program of the release"),
                )
                .arg(
                    Arg::new("arguments")
                        .last(true)
                        .num_args(0..)
                        .value_parser(value_parser!(OsString))
                        .help("What the program is given"),
                ),
        )
        .subcommand(hook_command())
        .subcommand(
            Command::new("remove")
                .about("Takes one release away, and leaves the rest as it is")
                .arg(prefix.clone())
                .arg(release.required(true))
                .arg(engine.clone()),
        )
}

/// `ignibyte-pair hook`.
fn hook_command() -> Command {
    Command::new("hook")
        .about(
            "Proves the pair of the app in this folder, and becomes its answer to a client's \
             hook. The app's lock is not held, for a hook builds nothing",
        )
        .arg(
            Arg::new("event")
                .required(true)
                .value_parser(["guard", "after"])
                .help(
                    "`guard`, before a call, which is refused when the pair is; or `after`, once \
                     it is over, which then says nothing",
                ),
        )
        .arg(
            Arg::new("prefix")
                .long("prefix")
                .required(true)
                .value_parser(value_parser!(OsString))
                .help("The folder of the releases, by its whole path"),
        )
}

/// Reads `NAME=FILE`.
fn named(text: &str) -> Result<(String, PathBuf), String> {
    text.split_once('=')
        .filter(|(name, path)| !name.is_empty() && !path.is_empty())
        .map(|(name, path)| (name.to_owned(), PathBuf::from(path)))
        .ok_or_else(|| "write it as NAME=FILE".to_owned())
}

/// The path of the argument `name`.
fn one<'given>(given: &'given ArgMatches, name: &str) -> Result<&'given Path, Refusal> {
    given
        .get_one::<PathBuf>(name)
        .map(PathBuf::as_path)
        .ok_or_else(|| Refusal::new(Word::Usage, format!("`--{name}` is not given")))
}

/// The text of the argument `name`, if it was given.
fn text<'given>(given: &'given ArgMatches, name: &str) -> Option<&'given str> {
    given.get_one::<String>(name).map(String::as_str)
}

/// `answer` as it is printed.
fn told<T: Serialize>(answer: &T) -> Result<String, Refusal> {
    serde_json::to_string_pretty(answer)
        .map_err(|error| Refusal::new(Word::Malformed, error.to_string()))
}

/// A release, as it is printed.
#[derive(Serialize)]
struct Told<'release> {
    engine: &'release str,
    provider: &'release str,
    revision: &'release str,
    /// The SHA-256 of its document.
    document: &'release str,
    path: &'release Path,
    programs: BTreeMap<&'release str, PathBuf>,
    /// Why its programs are not to be run, if they are not.
    #[serde(skip_serializing_if = "Option::is_none")]
    fault: Option<String>,
    /// Where they work.
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<&'release Path>,
}

impl<'release> Told<'release> {
    /// What is said of `release`.
    fn of(release: &'release Release) -> Self {
        let its = &release.known.provider;
        Self {
            engine: &its.engine,
            provider: &its.name,
            revision: &its.revision,
            document: &release.known.sha256,
            path: &release.path,
            programs: release.programs(),
            fault: None,
            folder: None,
        }
    }
}

/// `ignibyte-pair install`.
fn installed(given: &ArgMatches) -> Result<String, Refusal> {
    let from: Vec<(String, PathBuf)> = given
        .get_many::<(String, PathBuf)>("tool")
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let (release, is_new) = install(one(given, "prefix")?, one(given, "provider")?, &from)?;
    if !is_new {
        eprintln!("ignibyte-pair: the release is there already; nothing was installed");
    }
    told(&Told::of(&release))
}

/// What is in a folder of releases, as it is printed.
#[derive(Serialize)]
struct Listed<'release> {
    schema: &'static str,
    releases: Vec<Told<'release>>,
    /// Each folder in a release's place that is not trusted, and why.
    unsound: BTreeMap<String, String>,
}

/// `ignibyte-pair list`.
fn listed(given: &ArgMatches) -> Result<String, Refusal> {
    let (sound, unsound) = Prefix::open(one(given, "prefix")?)?.releases()?;
    let releases = sound.iter().map(|release| Told {
        fault: release.prove().err().map(|refusal| refusal.to_string()),
        ..Told::of(release)
    });
    told(&Listed {
        schema: "ignibyte.release-list/1",
        releases: releases.collect(),
        unsound: unsound
            .iter()
            .map(|one| (one.path.display().to_string(), one.why.to_string()))
            .collect(),
    })
}

/// The pair that the arguments of `where` and `run` ask for.
fn resolved(given: &ArgMatches) -> Result<Pair, Refusal> {
    let start = match given.get_one::<PathBuf>("project") {
        Some(project) => project.clone(),
        None => here()?,
    };
    resolve(
        one(given, "prefix")?,
        &start,
        text(given, "release"),
        text(given, "engine"),
    )
}

/// `ignibyte-pair where`.
fn found(pair: &Pair) -> Result<String, Refusal> {
    told(&Told {
        folder: Some(&pair.folder),
        ..Told::of(&pair.release)
    })
}

/// `ignibyte-pair run`: why nothing was started, for otherwise this is over.
fn started(given: &ArgMatches) -> Refusal {
    let arguments: Vec<OsString> = given
        .get_many::<OsString>("arguments")
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let name = text(given, "program").unwrap_or(GENERATOR);
    match resolved(given) {
        Ok(pair) => pair.run(name, &arguments),
        Err(refusal) => refusal,
    }
}

/// `ignibyte-pair hook`: why the call is refused, or nothing when it is over and there is no one
/// to refuse. Else this is over.
fn asked(given: &ArgMatches) -> Option<Refusal> {
    let event = text(given, "event").unwrap_or_default();
    let prefix = given.get_one::<OsString>("prefix").map(Path::new);
    let refusal = match prefix.filter(|prefix| prefix.is_absolute()) {
        Some(prefix) => here()
            .and_then(|folder| hooked(prefix, &folder))
            .map_or_else(
                |refusal| refusal,
                |pair| pair.run(GENERATOR, &["wf".into(), event.into()]),
            ),
        None => Refusal::new(
            Word::Usage,
            "the folder of the releases is no whole path; set `IGNIBYTE_RELEASES` to it where \
             the client is started",
        ),
    };
    (event != "after").then_some(refusal)
}

/// `ignibyte-pair remove`.
fn removed(given: &ArgMatches) -> Result<String, Refusal> {
    let revision = text(given, "release").unwrap_or_default();
    let was = remove(one(given, "prefix")?, revision, text(given, "engine"))?;
    Ok(was.map_or_else(
        || format!("ended the removal of {revision} that was begun"),
        |path| format!("removed {}", path.display()),
    ))
}
