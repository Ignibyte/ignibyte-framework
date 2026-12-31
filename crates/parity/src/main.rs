//! `ignibyte-parity freeze` writes the manifest of an engine's inputs, and
//! `ignibyte-parity compare` says which cases of one manifest lost theirs in another. It
//! exits 0 when a manifest was written or every case is current, 1 when a case is not,
//! and 2 when something was refused: then nothing was written, and no case has a word.
//!
//! `ignibyte-parity trial` makes disposable copies of the trial, and runs the frozen cases on
//! them. It exits 1 when a check found a difference or an act went wrong, and 2 when a target
//! was refused.
//!
//! `ignibyte-parity results` reads what a run kept. It exits 0 when every case ended and
//! passed, 1 when one did not, and 2 when the folder is no run that agrees with itself.
//!
//! `ignibyte-parity join` holds two engines' runs to each other, and writes a private report.
//! It exits 0 when every case is matched, which is no pass, 1 when one is not, and 2 when
//! something was refused: then there is no report.
//!
//! `ignibyte-parity workflow` makes an exchange of a run of one change, reads one and names
//! where two differ. It exits 0 when it did or nothing differs, 1 when something does, and 2
//! when a record or a seal was refused.
//!
//! `ignibyte-parity receipt` says what a gate's log and receipt are enough for. It exits 0 when
//! all of it is known and the tree is the one that is here, 1 when it was read and something is
//! stale or unrecorded, and 2 when it is refused.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Arg;
use clap::ArgAction;
use clap::ArgMatches;
use clap::Command;
use clap::value_parser;

use ignibyte_parity::Error;
use ignibyte_parity::compare;
use ignibyte_parity::compare::Reading;
use ignibyte_parity::freeze;
use ignibyte_parity::freeze::Later;
use ignibyte_parity::freeze::Places;
use ignibyte_parity::join;
use ignibyte_parity::join::Offer;
use ignibyte_parity::manifest::Manifest;
use ignibyte_parity::output;
use ignibyte_parity::output::Reader;
use ignibyte_parity::profile::Profile;
use ignibyte_parity::receipt;
use ignibyte_parity::receipt::Receipt;
use ignibyte_parity::receipt::Scope;
use ignibyte_parity::receipt::Standing;
use ignibyte_parity::receipt::claims;
use ignibyte_parity::receipt::claims::Claim;
use ignibyte_parity::results::Results;
use ignibyte_parity::trial;
use ignibyte_parity::workflow;
use ignibyte_parity::workflow::compare as runs;
use ignibyte_parity::workflow::project;

/// The exit code of a refusal.
const REFUSED: u8 = 2;

fn main() -> ExitCode {
    let matches = match command().try_get_matches() {
        Ok(matches) => matches,
        Err(error) => {
            // Nothing is left to say it with, when the terminal is gone.
            let _ = error.print();
            return ExitCode::from(if error.use_stderr() { REFUSED } else { 0 });
        }
    };
    let done = match matches.subcommand() {
        Some(("freeze", given)) => freeze(given),
        Some(("compare", given)) => compare(given),
        Some(("results", given)) => results(given),
        Some(("join", given)) => join(given),
        Some(("workflow", given)) => workflow(given),
        Some(("receipt", given)) => receipt(given),
        Some(("trial", given)) => here().and_then(|root| trial::command::run(given, &root)),
        _ => Ok(ExitCode::from(REFUSED)),
    };
    done.unwrap_or_else(|error| {
        eprintln!("ignibyte-parity: {error}");
        match error {
            Error::Failed(_) => ExitCode::FAILURE,
            _ => ExitCode::from(REFUSED),
        }
    })
}

/// The command line.
fn command() -> Command {
    let path = |name: &'static str| Arg::new(name).value_parser(value_parser!(PathBuf));
    let pair = |name: &'static str, value: &'static str| {
        Arg::new(name)
            .long(name)
            .value_name(value)
            .action(ArgAction::Append)
            .value_parser(named)
    };
    let repo = pair("repo", "NAME=GIT_FOLDER").help("Where a repository of the profile is");
    Command::new("ignibyte-parity")
        .about("Freezes what a comparison of two engines stands on. It runs no other engine.")
        .subcommand_required(true)
        .subcommand(
            Command::new("freeze")
                .about("Writes the manifest of an engine's inputs")
                .arg(path("profile").long("profile").required(true))
                .arg(path("out").long("out").required(true))
                .arg(repo.clone())
                .arg(pair("at", "NAME=COMMIT").help("A later commit of a repository"))
                .arg(pair("overlay", "NAME=FOLDER").help("Local files, put over the commit"))
                .arg(
                    path("parent")
                        .long("parent")
                        .help("The manifest a later one is made beside"),
                ),
        )
        .subcommand(
            Command::new("compare")
                .about("Says which cases of the first manifest lost their inputs in the second")
                .arg(path("old").required(true))
                .arg(path("new").required(true))
                .arg(
                    path("profile")
                        .long("profile")
                        .help("Makes both again from their sources first"),
                )
                .arg(repo),
        )
        .subcommand(
            Command::new("results")
                .about("Says what a run kept of each case")
                .arg(path("folder").required(true)),
        )
        .subcommand(join_command())
        .subcommand(workflow_command())
        .subcommand(receipt_command())
        .subcommand(trial::command::command())
}

/// The command line of `join`.
fn join_command() -> Command {
    let path = |name: &'static str| {
        let one = Arg::new(name).long(name);
        one.value_parser(value_parser!(PathBuf))
    };
    let many = |name: &'static str| path(name).action(ArgAction::Append);
    Command::new("join")
        .about("Holds two engines' runs of the same cases to each other")
        .arg(
            path("one")
                .num_args(1..=2)
                .value_names(["MANIFEST", "RUN"])
                .required(true)
                .help("The first engine's manifest, and its run if there is one"),
        )
        .arg(
            path("other")
                .num_args(1..=2)
                .value_names(["MANIFEST", "RUN"])
                .required(true)
                .help("The second engine's"),
        )
        .arg(many("control").help("A control of either engine, once for each"))
        .arg(
            Arg::new("case")
                .long("case")
                .action(ArgAction::Append)
                .help("Tells this case alone, once all were joined"),
        )
        .arg(
            path("out")
                .required(true)
                .help("The private file the report is written to"),
        )
}

/// The command line of `workflow`.
fn workflow_command() -> Command {
    let path = |name: &'static str| {
        let one = Arg::new(name).value_parser(value_parser!(PathBuf));
        one.required(true)
    };
    Command::new("workflow")
        .about("Tells a run of one change so that two engines' may be compared")
        .subcommand_required(true)
        .subcommand(
            Command::new("project")
                .about("Writes the exchange of a run of our own engine's")
                .arg(path("app").help("The application's folder"))
                .arg(Arg::new("run").required(true).help("The run's name"))
                .arg(
                    Arg::new("revision")
                        .long("revision")
                        .help("The engine's own commit"),
                )
                .arg(
                    path("out")
                        .long("out")
                        .help("The private file it is written to"),
                ),
        )
        .subcommand(
            Command::new("read")
                .about("Holds an exchange to itself, and with --from to its native record")
                .arg(path("exchange"))
                .arg(
                    path("from")
                        .long("from")
                        .required(false)
                        .help("The application whose record it was made of"),
                ),
        )
        .subcommand(
            Command::new("compare")
                .about("Names where two runs differ")
                .arg(path("one"))
                .arg(path("other")),
        )
}

/// The command line of `receipt`.
fn receipt_command() -> Command {
    let path = |name: &'static str| Arg::new(name).value_parser(value_parser!(PathBuf));
    Command::new("receipt")
        .about("Says what a gate is enough for, and what each of its proofs leaves out")
        .arg(
            path("log")
                .required_unless_present("claim")
                .help("The log of `bin/gate.sh`"),
        )
        .arg(
            path("receipt")
                .long("receipt")
                .requires("log")
                .help("The receipt that the log names"),
        )
        .arg(
            Arg::new("for")
                .long("for")
                .value_parser(["milestone"])
                .requires("log")
                .help("Refuses a gate that is not enough for it"),
        )
        .arg(
            Arg::new("tool")
                .long("tool")
                .value_name("NAME=FILE")
                .action(ArgAction::Append)
                .value_parser(named)
                .requires("log")
                .help("Holds a program to the one that ran"),
        )
        .arg(
            Arg::new("claim")
                .long("claim")
                .value_name("PROOF")
                .help("Tells this proof alone, by its name"),
        )
}

/// Runs `receipt`.
fn receipt(given: &ArgMatches) -> Result<ExitCode, Error> {
    let root = here()?;
    let text = |path: &PathBuf| {
        fs::read_to_string(path).map_err(|source| Error::Io {
            doing: "read",
            path: path.clone(),
            source,
        })
    };
    let alone = given.get_one::<String>("claim");
    let Some(log) = given.get_one::<PathBuf>("log") else {
        print!("{}", told_claims(&claims::all(&root)?, alone)?);
        println!("proved: not known, for no gate's log was given");
        return Ok(ExitCode::FAILURE);
    };
    let sealed = given.get_one::<PathBuf>("receipt").map(text).transpose()?;
    let read = Receipt::read(&text(log)?, sealed.as_deref())?;
    if given.contains_id("for") {
        read.is_for(Scope::Full)?;
    }
    for (name, file) in pairs(given, "tool")? {
        let bytes = fs::read(&file).map_err(|source| Error::Io {
            doing: "read",
            path: PathBuf::from(&file),
            source,
        })?;
        read.is_tool(&name, &bytes)?;
    }
    let mut open = read.open();
    // The sources that say what was proved are those of this tree, and of no other.
    let told = match read.standing(&receipt::fingerprint(&root)?) {
        Standing::Current => {
            let claims = claims::all(&root)?;
            claims::proved(&claims, &read.log)?;
            told_claims(&claims, alone)?
        }
        Standing::Stale(now) => {
            open.push(format!(
                "stale: this checkout is {now}, so nothing here was gated by it"
            ));
            String::new()
        }
        Standing::Unrecorded => String::new(),
    };
    if told.is_empty() {
        open.push("claims: not told, for the proofs here are not shown to be the log's".to_owned());
    }
    print!("{read}{told}");
    for one in &open {
        println!("open: {one}");
    }
    Ok(if open.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `claims`, or the one named `alone`, as they are printed.
fn told_claims(claims: &[Claim], alone: Option<&String>) -> Result<String, Error> {
    let is_named = |claim: &&Claim| {
        alone.is_none_or(|name| {
            claim.proof == *name || claim.proof.split(' ').next_back() == Some(name.as_str())
        })
    };
    let named: Vec<String> = claims
        .iter()
        .filter(is_named)
        .map(ToString::to_string)
        .collect();
    match alone {
        Some(name) if named.is_empty() => {
            Err(Error::Refused(format!("no proof is named `{name}`")))
        }
        _ => Ok(format!("{}tests: {}\n", named.concat(), claims::LINKS)),
    }
}

/// Runs `workflow`.
fn workflow(given: &ArgMatches) -> Result<ExitCode, Error> {
    match given.subcommand() {
        Some(("project", given)) => {
            let (root, out) = (here()?, path(given, "out"));
            let word = |name: &str| given.get_one::<String>(name).map(String::as_str);
            let app = path(given, "app");
            let run = word("run").unwrap_or_default();
            let exchange = project::project(&app, run, word("revision"))?;
            output::write(&out, &exchange.text()?, Reader::Owner, &root)?;
            print!("{exchange}");
            Ok(ExitCode::SUCCESS)
        }
        Some(("read", given)) => {
            let exchange = workflow::read(&path(given, "exchange"))?;
            let provenance = if let Some(app) = given.get_one::<PathBuf>("from") {
                project::again(&exchange, app)?;
                "made again from its native record, and the same"
            } else {
                "not checked; it agrees with itself alone"
            };
            println!("{exchange}provenance: {provenance}");
            Ok(ExitCode::SUCCESS)
        }
        Some(("compare", given)) => {
            let one = workflow::read(&path(given, "one"))?;
            let other = workflow::read(&path(given, "other"))?;
            let compared = runs::compare(&one, &other);
            print!("{compared}");
            Ok(if compared.is_same() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        _ => Ok(ExitCode::from(REFUSED)),
    }
}

/// Runs `freeze`.
fn freeze(given: &ArgMatches) -> Result<ExitCode, Error> {
    let places = places(given)?;
    let profile = Profile::read(&path(given, "profile"))?;
    let out = path(given, "out");
    let reader = if profile.private {
        Reader::Owner
    } else {
        Reader::Anyone
    };
    // Asked before the reading, which may be long, and again as it is written.
    output::may_write(&out, reader, &places.root)?;
    let folders = pairs(given, "overlay")?.into_iter();
    let later = Later {
        at: pairs(given, "at")?,
        overlays: folders
            .map(|(name, folder)| (name, PathBuf::from(folder)))
            .collect(),
        parent: given.get_one::<PathBuf>("parent").cloned(),
    };
    let manifest = freeze::freeze(&profile, &places, &later)?;
    output::write(&out, &manifest.text(), reader, &places.root)?;
    println!("{}", told(&manifest));
    Ok(ExitCode::SUCCESS)
}

/// Runs `compare`.
fn compare(given: &ArgMatches) -> Result<ExitCode, Error> {
    let (old, new) = (path(given, "old"), path(given, "new"));
    let was = Manifest::read(&old)?;
    let is = Manifest::read(&new)?;
    // What can be told from the two alone is told first, so a pair of two engines is
    // refused as that, whatever the profile.
    let mut compared = compare::compare(&was, &is, Reading::Alone)?;
    if let Some(profile) = given.get_one::<PathBuf>("profile") {
        let places = places(given)?;
        let profile = Profile::read(profile)?;
        let sides = [(&old, &was), (&new, &is)];
        for (path, read) in sides {
            if !read.manifest.has_local() {
                freeze::again(read, path, &profile, &places)?;
            }
        }
        compared = compare::compare(&was, &is, Reading::Again)?;
    }
    print!("{compared}");
    Ok(if compared.is_current() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Runs `results`.
fn results(given: &ArgMatches) -> Result<ExitCode, Error> {
    let results = Results::read(&path(given, "folder"))?;
    print!("{results}");
    if results.run.control.is_some() {
        match results.control() {
            Ok(_) => println!("the control shows a failure, and a case cut short"),
            Err(fault) => println!("the control shows nothing: {fault}"),
        }
    }
    Ok(if results.is_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Runs `join`.
fn join(given: &ArgMatches) -> Result<ExitCode, Error> {
    let root = here()?;
    let out = path(given, "out");
    // Asked before the reading, and again as it is written.
    output::may_write(&out, Reader::Owner, &root)?;
    let offers = [offer(given, "one"), offer(given, "other")];
    let controls: Vec<PathBuf> = many(given, "control");
    let mut joined = join::join(&offers, &controls)?;
    let cases: Vec<String> = many(given, "case");
    if !cases.is_empty() {
        joined.only(&cases)?;
    }
    output::write(&out, &joined.text()?, Reader::Owner, &root)?;
    print!("{joined}");
    Ok(if joined.is_matched() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The manifest, and the run if there is one, that `name` was given.
fn offer(given: &ArgMatches, name: &str) -> Offer {
    let mut paths = many(given, name).into_iter();
    Offer {
        manifest: paths.next().unwrap_or_default(),
        run: paths.next(),
    }
}

/// All that `name` was given.
fn many<T: Clone + Send + Sync + 'static>(given: &ArgMatches, name: &str) -> Vec<T> {
    given
        .get_many::<T>(name)
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

/// What a manifest holds, in a few lines.
fn told(manifest: &Manifest) -> String {
    let counts = manifest
        .counts
        .iter()
        .map(|one| format!("{} {}", one.found, one.name));
    let files = manifest
        .repositories
        .iter()
        .filter(|one| one.files() > 0)
        .map(|one| format!("{} files of {}", one.files(), one.name));
    let counted: Vec<String> = counts.chain(files).collect();
    let mut lines = vec![format!("{}: {}", manifest.engine, counted.join(", "))];
    let odd = manifest.counts.iter().filter(|one| one.pinned != one.found);
    lines.extend(odd.map(|one| format!("{} pinned {}, found {}", one.name, one.pinned, one.found)));
    lines.extend(
        manifest
            .dated
            .iter()
            .map(|day| format!("its cases are of {day}")),
    );
    lines.extend(manifest.parent.iter().map(|one| format!("beside {one}")));
    for one in &manifest.repositories {
        let local = one.local.iter();
        lines.extend(local.map(|file| format!("local change: {file} of {}", one.name)));
    }
    let absent = manifest.absent.iter();
    lines.extend(absent.map(|one| format!("absent: {} ({}): {}", one.name, one.owner, one.why)));
    lines.join("\n")
}

/// The top of the checkout the command is run in.
fn here() -> Result<PathBuf, Error> {
    let here = env::current_dir().map_err(|source| Error::Io {
        doing: "find",
        path: PathBuf::from("."),
        source,
    })?;
    Places::root(&here)
}

/// The checkout the command is run in, with the folders `--repo` names.
fn places(given: &ArgMatches) -> Result<Places, Error> {
    let here = env::current_dir().map_err(|source| Error::Io {
        doing: "find",
        path: PathBuf::from("."),
        source,
    })?;
    let folders = pairs(given, "repo")?.into_iter();
    Ok(Places {
        root: Places::root(&here)?,
        folders: folders
            .map(|(name, folder)| (name, here.join(folder)))
            .collect(),
    })
}

/// The path given for `name`, which the command line requires.
fn path(given: &ArgMatches, name: &str) -> PathBuf {
    given.get_one::<PathBuf>(name).cloned().unwrap_or_default()
}

/// The pairs given for `name`, each name once.
fn pairs(given: &ArgMatches, name: &str) -> Result<BTreeMap<String, String>, Error> {
    let mut pairs = BTreeMap::new();
    let all = given
        .get_many::<(String, String)>(name)
        .unwrap_or_default()
        .cloned();
    for (key, value) in all {
        if pairs.contains_key(&key) {
            return Err(Error::Revision(format!("--{name} names `{key}` twice")));
        }
        pairs.insert(key, value);
    }
    Ok(pairs)
}

/// Reads `<name>=<value>`.
fn named(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((name, value)) if !name.is_empty() && !value.is_empty() => {
            Ok((name.to_owned(), value.to_owned()))
        }
        _ => Err("expected <name>=<value>".to_owned()),
    }
}
