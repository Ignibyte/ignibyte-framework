//! The scenarios that move the app's clock, each run in a round of its own: a database
//! emptied for it, and a server whose clock its steps set by a Unix socket.
//!
//! The server is a small program beside the app, never a part of it. It is in this binary
//! as text, and is written into the app's `target/clock/` and built there, only when a
//! scenario that says `clock` is run.

use std::fs;
use std::fs::DirBuilder;
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use super::Chosen;
use super::Ready;
use super::seen::Shown;
use crate::engine;
use crate::entity;
use crate::error::Error;
use crate::product;
use crate::surface;
use crate::tool;

/// Where the program is written and its rounds leave their files. It is cargo's folder,
/// which git ignores.
const FOLDER: &str = "target/clock";

/// The folder in it of a round's socket, which its owner alone may open.
const SOCKETS: &str = "socket";

/// The program.
const PROGRAM: &str = include_str!("clock/program.rs");

/// Its package, and so its binary.
const NAME: &str = "ignibyte-clock";

/// The variable that names a round's socket, to its server and to its steps.
pub(crate) const SOCKET: &str = "SCENARIO_CLOCK";

/// What a run is held by: a script for node, which Playwright needs already.
const HOLD: &str = include_str!("clock/hold.cjs");

/// The variable that names the process a run is held by.
const HOLDER: &str = "SCENARIO_HOLDER";

/// The tables of an app's manifest that say where its dependencies come from. The program
/// is a workspace of its own, which would not have them.
const REPLACED: [&str; 2] = ["patch", "replace"];

/// Has the command `arguments` held, when it runs a scenario of `names` that moves the
/// clock: this process becomes the one that holds it, and starts the command again. A
/// signal ends a program of Rust's own at once, and would leave the round's server. It
/// returns when there is nothing to hold, which is so for every other run, or it is held.
///
/// # Errors
///
/// [`Error::Refused`] when node cannot be started, and [`Error::Io`] when this program
/// cannot be found.
pub(crate) fn held(root: &Path, names: &[String], arguments: &[String]) -> Result<(), Error> {
    // What is wrong with the model or a name is the command's to say.
    let Ok(model) = product::model(root) else {
        return Ok(());
    };
    let moves = super::chosen(&model, names).is_ok_and(|all| all.iter().any(|one| one.has_clock));
    let holder = std::env::var(HOLDER).unwrap_or_default();
    if !moves || holder == process::parent_id().to_string() {
        return Ok(());
    }
    let own = std::env::current_exe().map_err(Error::io("find ignibyte"))?;
    let error = Command::new("node")
        .args(["--eval", HOLD, "--"])
        .arg(own)
        .args(arguments)
        .current_dir(root)
        .exec();
    Err(Error::Refused(format!("`node` cannot be run: {error}")))
}

/// Writes the program for the app at `root`, and builds it on the app's own locked
/// dependencies, into the app's target folder: what it was built as.
///
/// # Errors
///
/// [`Error::Refused`] when the app's manifest names no package or replaces a dependency,
/// and when the build fails; [`Error::Io`] when the program cannot be written.
pub(super) fn built(root: &Path) -> Result<String, Error> {
    let home = root.join(FOLDER);
    gone(&home)?;
    fs::create_dir_all(home.join("src")).map_err(Error::io(format!("make {FOLDER}")))?;
    let own = engine::read(&root.join("Cargo.toml"))?.unwrap_or_default();
    let lock = engine::read(&root.join("Cargo.lock"))?.unwrap_or_default();
    for (file, text) in [
        ("Cargo.toml", manifest(&own)?.as_str()),
        ("Cargo.lock", lock.as_str()),
        ("src/main.rs", PROGRAM),
    ] {
        fs::write(home.join(file), text).map_err(Error::io(format!("write {FOLDER}/{file}")))?;
    }
    let target = surface::target();
    let own_manifest = format!("{FOLDER}/Cargo.toml");
    // Every dependency is the app's, which is built by now: nothing is fetched.
    let arguments = [
        "build",
        "--quiet",
        "--offline",
        "--manifest-path",
        own_manifest.as_str(),
        "--target-dir",
        target.as_str(),
    ];
    tool::run(root, "cargo", &arguments, &[])?;
    let binary = std::path::absolute(root.join(format!("{target}/debug/{NAME}")))
        .map_err(Error::io("find the clock's program"))?;
    Ok(binary.to_string_lossy().into_owned())
}

/// The program's manifest, from the app's: the app is its one dependency, and is built in
/// the app's own profiles, so that what is built already is used again.
fn manifest(own: &str) -> Result<String, Error> {
    let own: toml::Table = toml::from_str(own)
        .map_err(|error| Error::Refused(format!("`Cargo.toml` cannot be read: {error}")))?;
    if let Some(table) = REPLACED.iter().find(|table| own.contains_key(**table)) {
        return Err(Error::Refused(format!(
            "`Cargo.toml` has a `[{table}]`, which the program that moves a scenario's clock \
             would be built without; a scenario with `clock = true` needs an app without one"
        )));
    }
    let name = own
        .get("package")
        .and_then(|package| package.get("name")?.as_str())
        .ok_or_else(|| Error::Refused("`Cargo.toml` names no package".to_owned()))?;
    // First, since a key after a table's heading is that table's.
    let profiles = own
        .get("profile")
        .map(|profile| format!("profile = {}\n\n", inline(profile)))
        .unwrap_or_default();
    Ok(format!(
        "{profiles}[workspace]\n\n[package]\nname = \"{NAME}\"\nversion = \"0.0.0\"\n\
         edition = \"2024\"\npublish = false\n\n[dependencies.app]\npackage = {}\npath = \"../..\"\n",
        entity::quote(name)
    ))
}

/// `value` on one line, as TOML.
fn inline(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => entity::quote(text),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => format!("{number:?}"),
        toml::Value::Boolean(flag) => flag.to_string(),
        toml::Value::Datetime(moment) => moment.to_string(),
        toml::Value::Array(all) => {
            let all: Vec<String> = all.iter().map(inline).collect();
            format!("[{}]", all.join(", "))
        }
        toml::Value::Table(table) => {
            let pairs: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{} = {}", entity::quote(key), inline(value)))
                .collect();
            format!("{{ {} }}", pairs.join(", "))
        }
    }
}

/// Runs `one` alone, the `nth` time, on a server of `program` and a database emptied for
/// it, and adds what it showed to `shown`. What its browser leaves of a failure is kept apart from every other round's.
///
/// # Errors
///
/// What [`Ready::emptied`] returns, [`Error::Io`] when the socket's folder cannot be made
/// or removed, and [`Error::Refused`] when the scenario fails.
pub(super) fn round(
    root: &Path,
    program: &str,
    one: &Chosen<'_>,
    nth: usize,
    shown: &mut Shown,
) -> Result<(), Error> {
    let ready = Ready::emptied(root, program.to_owned())?;
    let sockets = root.join(FOLDER).join(SOCKETS);
    gone(&sockets)?;
    DirBuilder::new()
        .mode(0o700)
        .create(&sockets)
        .map_err(Error::io(format!("make {FOLDER}/{SOCKETS}")))?;
    // From the app's root, where the server and the steps both run: the whole path of an
    // app deep in a disk is longer than a socket's may be.
    let port = ready.address.rsplit(':').next().unwrap_or_default();
    let socket = format!("{FOLDER}/{SOCKETS}/{port}");
    // A folder for each name: joined by a hyphen, two scenarios could have one between them.
    let results = format!("{FOLDER}/results/{}/{}/{nth}", one.capability, one.id);
    let mut environment = ready.environment().to_vec();
    environment.push((SOCKET, socket.as_str()));
    let arguments = ["--output", &results, &one.file()];
    let ran = super::play(root, &arguments, &environment, shown);
    // The scenario's own failure is the one to tell.
    let cleaned = gone(&sockets);
    ran.and(cleaned)
}

/// Deletes the folder `dir`, when it is there.
fn gone(dir: &Path) -> Result<(), Error> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(Error::io(format!("empty {}", dir.display()))(error))
        }
        _ => Ok(()),
    }
}
