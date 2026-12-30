//! `ignibyte-parity freeze` writes the manifest of an engine's inputs, and
//! `ignibyte-parity compare` says which cases of one manifest lost theirs in another. It
//! exits 0 when a manifest was written or every case is current, 1 when a case is not,
//! and 2 when something was refused: then nothing was written, and no case has a word.
//!
//! `ignibyte-parity trial` makes disposable copies of the trial. It exits 1 when a check
//! found a difference or an act went wrong, and 2 when a target was refused.

use std::collections::BTreeMap;
use std::env;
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
use ignibyte_parity::manifest::Manifest;
use ignibyte_parity::output;
use ignibyte_parity::output::Reader;
use ignibyte_parity::profile::Profile;
use ignibyte_parity::trial;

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
        .about("Freezes what a comparison of two engines stands on. It runs no engine.")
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
        .subcommand(trial::command::command())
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
