//! What a run of the frozen cases stood on, measured as it begins: what another engine's run
//! must have the same, and what is this engine's own.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::plain;
use crate::trial::copy;
use crate::trial::copy::Copy;
use crate::trial::set::Set;

/// The toolchain a set is built with, under the user's home, as the build has it.
const TOOLCHAIN: &str = ".rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/bin";

/// npm, which the build runs.
const NPM: &str = "/usr/local/bin/npm";

/// The browser of the frozen config, as Playwright's list names it.
const BROWSER: &str = "chromium-headless-shell";

/// What says which system the host has.
const RELEASE: &str = "/etc/os-release";

/// What settles each input the frozen manifest names as absent.
const SETTLES: [(&str, &str); 9] = [
    (
        "starting rows",
        "the state each round began with, by its digest",
    ),
    (
        "order and shared state",
        "`order`, and what each case changed",
    ),
    ("clocks", "`conditions`: a clock for each reader"),
    ("compiler binary", "`own`: rustc and cargo"),
    ("app and tool binaries", "`own`: program and tool"),
    ("node and npm", "`conditions`: node; `own`: npm"),
    ("browser binary", "`conditions`: browser"),
    ("database image", "`conditions`: database"),
    ("host", "`own`: host and environment"),
];

/// Facts by their names.
pub(super) type Facts = BTreeMap<String, String>;

/// Playwright's list of the browsers it is for.
#[derive(Deserialize)]
struct Browsers {
    /// Each of them.
    browsers: Vec<Browser>,
}

/// A browser of that list.
#[derive(Deserialize)]
struct Browser {
    /// Its name.
    name: String,
    /// The one Playwright runs.
    revision: String,
}

/// The part of a `package.json` that is read.
#[derive(Deserialize)]
struct Package {
    /// Its version.
    version: String,
}

/// What another engine's run must have the same as one on `copy`.
pub(super) fn conditions(copy: &Copy<'_>) -> Result<Facts, Error> {
    let set = copy.set;
    let fixture = &set.fixture;
    let modules = set.path.join("base/trial/node_modules");
    let runner: Package = json(&modules.join("playwright/package.json"))?;
    let said = copy.ask("SHOW server_version; SHOW timezone; SHOW lc_messages;")?;
    let said: Vec<&str> = said.lines().collect();
    let node = Path::new(copy::NODE);
    let app = format!("runs from {}, {}", fixture.start, fixture.zone);
    let zone = &fixture.browser_zone;
    let drivers =
        "mail log, queue database, session database, cache database, files on a disk of its own";
    Ok(facts([
        (
            "fixture",
            format!("{} {}", fixture.name, word(&fixture.digest())),
        ),
        ("fixture inputs", word(&fixture.inputs())),
        ("clock of the app", app.clone()),
        ("clock of a command", app),
        (
            "clock of node",
            format!("runs from {}, {zone}", fixture.start),
        ),
        ("clock of the browser", format!("the host's, {zone}")),
        ("clock of the database", "the host's".to_owned()),
        ("database", format!("{} {}", fixture.image, said.join(", "))),
        ("locale of the database", fixture.locale.clone()),
        ("node", measured(node, &["--version"])?),
        ("runner", format!("playwright {}", runner.version)),
        ("browser", measured(&browser(&modules)?, &["--version"])?),
        ("drivers", drivers.to_owned()),
        ("limits", "one worker, no retry, 30000 ms a case".to_owned()),
    ]))
}

/// What is this engine's own in a run on `copy`. Its processes were given the variables
/// `names`, and `instruments` stood beside the cases.
pub(super) fn own(
    copy: &Copy<'_>,
    names: &[&str],
    instruments: &[(&str, &str)],
) -> Result<Facts, Error> {
    let set = copy.set;
    let home =
        std::env::home_dir().ok_or_else(|| Error::Failed("this user has no home".to_owned()))?;
    let tools = home.join(TOOLCHAIN);
    let app = set.path.join("base/trial");
    let npm = Path::new(NPM)
        .canonicalize()
        .map_err(Error::io("read", NPM))?;
    let mut own = facts([
        ("rustc", measured(&tools.join("rustc"), &["--version"])?),
        ("cargo", measured(&tools.join("cargo"), &["--version"])?),
        ("npm", measured(&npm, &["--version"])?),
        ("program", sum(&set.program())?),
        ("tool", sum(Path::new("/proc/self/exe"))?),
        ("tool sources", sources(set)?),
        ("Cargo.lock", sum(&app.join("Cargo.lock"))?),
        ("package-lock.json", sum(&app.join("package-lock.json"))?),
        ("host", host()?),
        ("environment", names.join(" ")),
    ]);
    let instruments = instruments
        .iter()
        .map(|(name, text)| ((*name).to_owned(), plain::declared(text.as_bytes())));
    own.extend(instruments);
    // What was run is the commit with these over it, and is not called the commit's.
    if !set.fixture.changed.is_empty() {
        let laid = set.fixture.changed.iter();
        let laid: String = laid
            .map(|one| format!("{} {} {}\n", one.sha256, one.mode, one.path))
            .collect();
        let count = set.fixture.changed.len();
        let sum = plain::declared(laid.as_bytes());
        own.insert(
            "laid over the commit".to_owned(),
            format!("{count} files, {sum}"),
        );
    }
    Ok(own)
}

/// What settles each input the frozen manifest names as absent.
pub(super) fn settles() -> Facts {
    facts(SETTLES.map(|(name, how)| (name, how.to_owned())))
}

/// The facts `all`, by name.
fn facts<const COUNT: usize>(all: [(&str, String); COUNT]) -> Facts {
    all.map(|(name, value)| (name.to_owned(), value)).into()
}

/// `digest` as a run writes one.
fn word(digest: &str) -> String {
    format!("sha256:{digest}")
}

/// The digest of the file at `path`.
fn sum(path: &Path) -> Result<String, Error> {
    let bytes = fs::read(path).map_err(Error::io("read", path))?;
    Ok(plain::declared(&bytes))
}

/// What `program` says to `words`, and its digest.
fn measured(program: &Path, words: &[&str]) -> Result<String, Error> {
    let output = Command::new(program)
        .args(words)
        .env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(Error::io("run", program))?;
    let said = String::from_utf8_lossy(&output.stdout);
    let said = said.lines().next().unwrap_or_default().trim();
    if !output.status.success() || said.is_empty() {
        let name = program.file_name().unwrap_or_default().display();
        return Err(Error::Failed(format!("{name} does not say its version")));
    }
    Ok(format!("{said} {}", sum(program)?))
}

/// The browser the Playwright in `modules` runs.
fn browser(modules: &Path) -> Result<PathBuf, Error> {
    let list: Browsers = json(&modules.join("playwright-core/browsers.json"))?;
    let one = list.browsers.into_iter().find(|one| one.name == BROWSER);
    let one = one.ok_or_else(|| Error::Failed(format!("Playwright names no {BROWSER}")))?;
    let folder = format!("{}-{}", BROWSER.replace('-', "_"), one.revision);
    Ok(copy::browsers()?
        .join(folder)
        .join("chrome-headless-shell-linux64/chrome-headless-shell"))
}

/// The JSON in the file at `path`.
fn json<T: DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let text = fs::read_to_string(path).map_err(Error::io("read", path))?;
    let name = path.file_name().unwrap_or_default().display();
    serde_json::from_str(&text).map_err(|_| Error::Failed(format!("{name} cannot be read")))
}

/// How many sources the tool has in the checkout, and the digest of their list: each file's
/// digest and path, by the path.
fn sources(set: &Set) -> Result<String, Error> {
    let top = set.root.join("crates/parity");
    let mut folders = vec![top.join("src"), top.join("fixtures")];
    let mut found = BTreeMap::new();
    found.insert("Cargo.toml".to_owned(), sum(&top.join("Cargo.toml"))?);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(Error::io("read", &folder))? {
            let entry = entry.map_err(Error::io("read", &folder))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(Error::io("read", &path))?;
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&top).unwrap_or(&path).display();
            // A link may lead out of the checkout, and is never followed.
            if !kind.is_file() {
                return Err(Error::Refused(format!("sources: {name} is no file")));
            }
            found.insert(name.to_string(), sum(&path)?);
        }
    }
    let lines: String = found
        .iter()
        .map(|(name, sum)| format!("{sum} {name}\n"))
        .collect();
    Ok(format!(
        "{} files {}",
        found.len(),
        plain::declared(lines.as_bytes())
    ))
}

/// The host's system, by its own words.
fn host() -> Result<String, Error> {
    let read = |path: &str| fs::read_to_string(path).map_err(Error::io("read", path));
    let kernel = read("/proc/sys/kernel/osrelease")?;
    let release = read(RELEASE)?;
    let name = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .unwrap_or("unnamed");
    Ok(format!(
        "{} {} {}, {}",
        std::env::consts::OS,
        kernel.trim(),
        std::env::consts::ARCH,
        name.trim_matches('"')
    ))
}
