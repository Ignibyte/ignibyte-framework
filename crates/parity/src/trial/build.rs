//! The one build of a set: the app's tree at the fixture's commit, with what is laid over it,
//! caches made from its locks alone, its stylesheet, and the program that gives it a clock.
//!
//! This is the only place that runs cargo or npm. Each runs to its end, however long, in a
//! group of its own, so that no signal to this program reaches it.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use serde::Deserialize;
use serde_json::json;

use crate::digest;
use crate::error::Error;
use crate::git::Places;
use crate::trial::fixture;
use crate::trial::process;
use crate::trial::process::Settings;
use crate::trial::record;
use crate::trial::set::Set;
use crate::trial::text;

/// Nothing answers there, so that a request to a network fails.
const NOWHERE: &str = "http://127.0.0.1:9";

/// Where a crate of the lock must come from.
const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The toolchain's own programs, under the user's home.
const TOOLCHAIN: &str = ".rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/bin";

/// The crates this machine has fetched before, under the user's home.
const CRATES: &str = ".cargo/registry/cache";

/// The tarballs npm has fetched before, under the user's home.
const TARBALLS: &str = ".npm/_cacache/content-v2/sha512";

/// The package of the program with a clock, but for the version of the framework, which goes
/// between. Its lock is the app's, and itself.
const PACKAGE: [&str; 2] = [
    r#"[workspace]

[package]
name = "parity-clock"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
app = { package = "ignibyte-trial", path = "../trial" }
laravel-rust = { version = "="#,
    r#"", default-features = false, features = ["database-postgres", "minijinja"] }
serde_json = "1"
tokio = { version = "1", features = ["rt"] }

[profile.dev]
debug = "line-tables-only"

[profile.dev.package."*"]
debug = false
"#,
];

/// A `Cargo.lock`.
#[derive(Debug, Deserialize)]
struct CargoLock {
    /// Its packages.
    package: Vec<Package>,
}

/// A package of a `Cargo.lock`.
#[derive(Debug, Deserialize)]
struct Package {
    /// Its name.
    name: String,
    /// Its version.
    version: String,
    /// Where it comes from, or none for one of the workspace.
    source: Option<String>,
    /// The SHA-256 of its archive.
    checksum: Option<String>,
}

/// A `package-lock.json`.
#[derive(Debug, Deserialize)]
struct NpmLock {
    /// Its packages, by their folders.
    packages: BTreeMap<String, Tarball>,
}

/// A package of a `package-lock.json`.
#[derive(Debug, Deserialize)]
struct Tarball {
    /// The digest of its tarball, or none for the app itself.
    integrity: Option<String>,
    /// Whether npm may leave it out.
    #[serde(default)]
    optional: bool,
}

/// Sets the app's tree out in `into`, a folder that is there: `trial/` and the
/// toolchain's file, with the fixture's files over them.
pub(super) fn tree(set: &Set, into: &Path) -> Result<(), Error> {
    let places = Places {
        root: set.root.clone(),
        folders: BTreeMap::new(),
    };
    let archive = into.join("tree.tar");
    let paths = ["trial", "rust-toolchain.toml"];
    places.repository("ignibyte", /* is_here */ true)?.archive(
        &set.fixture.commit,
        &paths,
        &archive,
    )?;
    unpack(&archive, into)?;
    fs::remove_file(&archive).map_err(Error::io("remove", &archive))?;
    for (path, bytes) in set.fixture.laid(&set.root)? {
        if !paths.iter().any(|one| Path::new(&path).starts_with(one)) {
            continue;
        }
        let place = into.join(&path);
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder).map_err(Error::io("make", folder))?;
        }
        record::file(&place, &bytes)?;
    }
    own(into)
}

/// Builds the app and its program with a clock.
pub(super) fn build(set: &Set) -> Result<(), Error> {
    let home =
        std::env::home_dir().ok_or_else(|| Error::Failed("this user has no home".to_owned()))?;
    let base = set.path.join("base");
    tree(set, &base)?;
    crates(&home, &base)?;
    tarballs(&home, &base)?;
    let settings = settings(set, &home, &base);
    let trial = base.join("trial");
    let npm = Path::new("/usr/local/bin/npm");
    let clean = [
        "ci",
        "--offline",
        "--ignore-scripts",
        "--no-audit",
        "--no-fund",
    ];
    run(set, "npm-ci", npm, &clean, &settings, &trial)?;
    run(set, "npm-build", npm, &["run", "build"], &settings, &trial)?;
    let clock = base.join("clock");
    record::folder(&clock)?;
    record::folder(&clock.join("src"))?;
    let package = PACKAGE.join(set.fixture.laravel());
    record::file(&clock.join("Cargo.toml"), package.as_bytes())?;
    record::file(&clock.join("src/main.rs"), fixture::PROGRAM.as_bytes())?;
    let (theirs, ours) = (trial.join("Cargo.lock"), clock.join("Cargo.lock"));
    fs::copy(&theirs, &ours).map_err(Error::io("copy", &theirs))?;
    let cargo = home.join(TOOLCHAIN).join("cargo");
    // It adds this package to the app's lock, and can fetch nothing.
    let locks = ["metadata", "--quiet", "--offline", "--format-version=1"];
    run(set, "clock-lock", &cargo, &locks, &settings, &clock)?;
    let mut added = packages(&ours)?;
    for name in packages(&theirs)? {
        added.retain(|one| *one != name);
    }
    if added != ["parity-clock 0.0.0"] {
        return Err(Error::Failed(
            "the program's lock is not the app's and itself".to_owned(),
        ));
    }
    let build = ["build", "--locked", "--offline"];
    run(set, "clock-build", &cargo, &build, &settings, &clock)?;
    if set.program().is_file() && trial.join("public/build/manifest.json").is_file() {
        own(&base)?;
        set.seal()
    } else {
        Err(Error::Failed(
            "the build left no program or no style".to_owned(),
        ))
    }
}

/// The name and version of each package of the lock at `path`, in order.
fn packages(path: &Path) -> Result<Vec<String>, Error> {
    let lock: CargoLock = lock(path)?;
    let named = |one: Package| format!("{} {}", one.name, one.version);
    Ok(lock.package.into_iter().map(named).collect())
}

/// The lock at `path`, which is TOML.
fn lock(path: &Path) -> Result<CargoLock, Error> {
    let text = fs::read_to_string(path).map_err(Error::io("read", path))?;
    toml::from_str(&text).map_err(|error| Error::Failed(format!("a lock cannot be read: {error}")))
}

/// Sets out the crates of the app's lock as a source of their own, each archive held to the
/// lock's SHA-256, and points cargo there.
fn crates(home: &Path, base: &Path) -> Result<(), Error> {
    let caches = home.join(CRATES);
    let entries = fs::read_dir(&caches).map_err(Error::io("read", &caches))?;
    let folders: Vec<PathBuf> = entries.filter_map(|one| Some(one.ok()?.path())).collect();
    let into = base.join("crates");
    record::folder(&into)?;
    for package in lock(&base.join("trial/Cargo.lock"))?.package {
        let Some(source) = package.source else {
            continue;
        };
        let name = format!("{}-{}", package.name, package.version);
        let missing = || Error::Failed(format!("the crate {name} is not here as its lock has it"));
        let sum = package.checksum.filter(|_| source == REGISTRY);
        let sum = sum.ok_or_else(missing)?;
        let mut archives = folders.iter().map(|one| one.join(format!("{name}.crate")));
        let is_it = |path: &PathBuf| fs::read(path).is_ok_and(|bytes| digest::of(&bytes) == sum);
        unpack(&archives.find(is_it).ok_or_else(missing)?, &into)?;
        let held = json!({ "files": {}, "package": sum }).to_string();
        let path = into.join(&name).join(".cargo-checksum.json");
        record::file(&path, held.as_bytes())?;
    }
    record::folder(&base.join("cargo"))?;
    let config = format!(
        "[source.crates-io]\nreplace-with = \"set\"\n\n[source.set]\ndirectory = \"{}\"\n\n\
         [net]\noffline = true\n",
        into.display()
    );
    record::file(&base.join("cargo/config.toml"), config.as_bytes())
}

/// Copies the tarballs of the app's npm lock into a cache of the set, each held to the
/// lock's SHA-512. One npm may leave out may be missing: it is for another system.
fn tarballs(home: &Path, base: &Path) -> Result<(), Error> {
    let path = base.join("trial/package-lock.json");
    let text = fs::read_to_string(&path).map_err(Error::io("read", &path))?;
    let lock: NpmLock = serde_json::from_str(&text)
        .map_err(|error| Error::Failed(format!("a lock cannot be read: {error}")))?;
    let (from, into) = (
        home.join(TARBALLS),
        base.join("npm/_cacache/content-v2/sha512"),
    );
    for (name, one) in lock.packages {
        let Some(integrity) = one.integrity else {
            continue;
        };
        let missing =
            || Error::Failed(format!("the package {name} is not here as its lock has it"));
        let sum = integrity.strip_prefix("sha512-").and_then(text::unbase64);
        let sum = digest::hex(&sum.ok_or_else(missing)?);
        let place = sum
            .split_at_checked(2)
            .and_then(|(first, rest)| Some((first, rest.split_at_checked(2)?)));
        let (first, (second, rest)) = place.ok_or_else(missing)?;
        let place = Path::new(first).join(second);
        match fs::read(from.join(&place).join(rest)) {
            Ok(bytes) if digest::long(&bytes) == sum => {
                let folder = into.join(&place);
                fs::create_dir_all(&folder).map_err(Error::io("make", &folder))?;
                record::file(&folder.join(rest), &bytes)?;
            }
            Err(_) if one.optional => {}
            _ => return Err(missing()),
        }
    }
    // npm refuses one file given as both.
    record::file(&base.join("npmrc-user"), b"")?;
    record::file(&base.join("npmrc-global"), b"")
}

/// The environment of a build.
fn settings(set: &Set, home: &Path, base: &Path) -> Settings {
    let mut settings = process::settings(&set.path.join("home"), &set.path.join("tmp"), "UTC");
    let path = format!(
        "{}:/usr/local/bin:/usr/bin:/bin",
        home.join(TOOLCHAIN).display()
    );
    settings.insert("PATH".to_owned(), path);
    let places = [
        ("CARGO_HOME", "cargo"),
        ("CARGO_TARGET_DIR", "target"),
        ("npm_config_cache", "npm"),
        ("npm_config_userconfig", "npmrc-user"),
        ("npm_config_globalconfig", "npmrc-global"),
    ];
    let places = places.map(|(name, place)| (name, base.join(place).display().to_string()));
    let words = [
        ("CARGO_NET_OFFLINE", "true"),
        ("npm_config_offline", "true"),
        ("npm_config_update_notifier", "false"),
        ("http_proxy", NOWHERE),
        ("https_proxy", NOWHERE),
        ("HTTP_PROXY", NOWHERE),
        ("HTTPS_PROXY", NOWHERE),
        ("ALL_PROXY", NOWHERE),
    ];
    let words = words.map(|(name, word)| (name, word.to_owned()));
    let all = places.into_iter().chain(words);
    settings.extend(all.map(|(name, value)| (name.to_owned(), value)));
    settings
}

/// Runs one program of the build to its end. What it says stays in the set's `logs/`.
fn run(
    set: &Set,
    name: &str,
    program: &Path,
    arguments: &[&str],
    settings: &Settings,
    folder: &Path,
) -> Result<(), Error> {
    if program.ends_with("cargo") && has_cargo()? {
        return Err(Error::Failed("another cargo runs: begin again".to_owned()));
    }
    let log = record::log(
        &set.path.join("logs").join(format!("{name}.log")),
        set.owner,
    )?;
    // Held as long as the program runs, this one's end included: the set stays till then.
    log.try_lock()
        .map_err(|_| Error::Refused(format!("build: {name} still runs")))?;
    let beside = log.try_clone().map_err(Error::io("open", name))?;
    let status = process::command(program, settings, folder)
        .args(arguments)
        .stdout(log)
        .stderr(beside)
        .process_group(0)
        .status()
        .map_err(Error::io("run", program))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Failed(format!("{name} failed: see the set's logs")))
    }
}

/// Whether a cargo or a rustc runs on this machine, by their names alone.
fn has_cargo() -> Result<bool, Error> {
    let output = Command::new("/usr/bin/ps")
        .args(["-C", "cargo,rustc", "-o", "comm="])
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .map_err(Error::io("run", "/usr/bin/ps"))?;
    Ok(!output.stdout.is_empty())
}

/// Sets the tar file `archive` out in `into`.
fn unpack(archive: &Path, into: &Path) -> Result<(), Error> {
    let (archive, into) = (archive.display(), into.display());
    let archive = format!("--file={archive}");
    let into = format!("--directory={into}");
    plain(
        "/usr/bin/tar",
        &["--extract", "--no-same-owner", &archive, &into],
    )
}

/// Makes all in `folder` its owner's alone.
fn own(folder: &Path) -> Result<(), Error> {
    let folder = folder.display().to_string();
    plain("/usr/bin/chmod", &["--recursive", "go=", &folder])
}

/// Runs a program of the system's, which must end well.
fn plain(program: &str, arguments: &[&str]) -> Result<(), Error> {
    let status = Command::new(program)
        .args(arguments)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .status()
        .map_err(Error::io("run", program))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Failed(format!("{program} failed")))
    }
}
