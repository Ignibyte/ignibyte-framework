//! Releases of a fictional engine, `reed`, side by side. Its two programs are small scripts
//! that write down that they were started, so a case knows what ran and what did not.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::io::ErrorKind;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use ignibyte_project::Asked;
use ignibyte_project::Known;
use ignibyte_project::Release;
use ignibyte_project::host;
use ignibyte_project::provider;
use ignibyte_project::record;
use ignibyte_project::sha256;
use serde_json::Value;

/// The programs of a release, by the names that ours have too.
const PROGRAMS: [&str; 2] = ["ignibyte", "ignibyte-gates"];

/// A listing: each path below a folder, with its mode, size, times, link and bytes.
type Listing = BTreeMap<PathBuf, String>;

/// One planted case: its name, what it does to a work, what it then asks, and the word of the
/// refusal.
type Case = (
    &'static str,
    fn(&Work) -> Result<(), String>,
    &'static [&'static str],
    &'static str,
);

/// An error as a pin tells it.
fn said(error: impl Display) -> String {
    error.to_string()
}

/// Writes `text` to `path`, and the folders above it.
fn put(path: &Path, text: &str) -> Result<(), String> {
    if let Some(above) = path.parent() {
        fs::create_dir_all(above).map_err(said)?;
    }
    fs::write(path, text).map_err(said)
}

/// Writes `text` to the program `path` in place of what is there.
fn swap(path: &Path, text: &str) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok() {
        fs::remove_file(path).map_err(said)?;
    }
    put(path, text)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(said)
}

/// What is below `folder`.
fn listing(folder: &Path, into: &mut Listing) -> Result<(), String> {
    for entry in fs::read_dir(folder).map_err(said)? {
        let path = entry.map_err(said)?.path();
        let its = fs::symlink_metadata(&path).map_err(said)?;
        let holds = if its.is_symlink() {
            fs::read_link(&path).map_err(said)?.display().to_string()
        } else if its.is_file() {
            sha256(&fs::read(&path).map_err(said)?)
        } else {
            String::new()
        };
        let facts = (its.mode(), its.len(), its.mtime(), its.mtime_nsec());
        into.insert(path.clone(), format!("{facts:?} {holds}"));
        if its.is_dir() {
            listing(&path, into)?;
        }
    }
    Ok(())
}

/// A folder of a case's own: two releases' programs and documents in `one` and `two`, a
/// project of `reed` in `app`, and `started`, which each program writes to.
struct Work {
    top: PathBuf,
}

impl Work {
    /// Makes the folder `name` anew, with nothing installed.
    fn new(name: &str) -> Result<Self, String> {
        let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("pair")
            .join(name);
        if top.exists() {
            fs::remove_dir_all(&top).map_err(said)?;
        }
        let its = Self { top };
        put(
            &its.at("reed.json"),
            &format!("{{\"reed-core\": \"{}\"}}\n", "c".repeat(40)),
        )?;
        put(
            &its.at("reed.toml"),
            "engine = \"reed\"\nname = \"reed-kit\"\n\
             [[tool]]\nname = \"ignibyte\"\nversion = \"1\"\n\
             [[tool]]\nname = \"ignibyte-gates\"\nversion = \"1\"\n\
             [lock]\nat = \"project\"\npath = \"reed.json\"\nformat = \"pins\"\nfamily = [\"reed-*\"]\n\
             [[marks]]\nall = [{ path = \"reed.txt\", first_line = \"a reed\" }]\n",
        )?;
        for (name, digit) in [("one", "1"), ("two", "2")] {
            for program in PROGRAMS {
                swap(&its.at(name).join(program), &its.script(name))?;
            }
            its.document(name, digit, &format!("{name}.json"))?;
        }
        put(&its.at("app/reed.txt"), "a reed\n")?;
        fs::copy(its.at("reed.json"), its.at("app/reed.json")).map_err(said)?;
        fs::create_dir_all(its.at("app/below")).map_err(said)?;
        fs::create_dir_all(its.at("plain")).map_err(said)?;
        Ok(its)
    }

    /// The same, with both releases installed and the project recorded at `one`.
    fn both(name: &str) -> Result<Self, String> {
        let its = Self::new(name)?;
        its.good(&Work::install("one"))?;
        its.good(&Work::install("two"))?;
        its.recorded("one")?;
        Ok(its)
    }

    /// The path `below` in it.
    fn at(&self, below: &str) -> PathBuf {
        self.top.join(below)
    }

    /// A program of the release `name`.
    fn script(&self, name: &str) -> String {
        let log = self.at("started");
        format!(
            "#!/bin/sh\necho \"{name} $0 $(pwd) $*\" >> '{}'\ncase \"$1\" in wait) read -r _;; fail) exit 7;; esac\n",
            log.display()
        )
    }

    /// The folder of the release with the commit of `digit`.
    fn release(&self, digit: &str) -> PathBuf {
        self.at("prefix/reed").join(digit.repeat(40))
    }

    /// Writes the document of the programs in the folder `name`, by the commit of `digit`.
    fn document(&self, name: &str, digit: &str, out: &str) -> Result<(), String> {
        let builds: Vec<(String, PathBuf)> = PROGRAMS
            .iter()
            .map(|program| ((*program).to_owned(), self.at(name).join(program)))
            .collect();
        let text = provider(&Release {
            profile: &self.at("reed.toml"),
            revision: &digit.repeat(40),
            lock: &self.at("reed.json"),
            builds: &builds,
            target: &host(),
        });
        put(&self.at(out), &text.map_err(said)?)
    }

    /// Records the project with the release `name`.
    fn recorded(&self, name: &str) -> Result<(), String> {
        let known = Known::open(&self.at(&format!("{name}.json"))).map_err(said)?;
        let asked = Asked {
            start: &self.at("app"),
            known: &[],
            engines: &[],
            root: None,
            tools: &[],
            target: &host(),
        };
        record(&asked, &known).map(|_| ()).map_err(said)
    }

    /// What is asked to install the release `name`.
    fn install(name: &str) -> Vec<String> {
        let mut words = vec!["install".to_owned(), "--provider".to_owned()];
        words.push(format!("{name}.json"));
        for program in PROGRAMS {
            words.extend(["--tool".to_owned(), format!("{program}={name}/{program}")]);
        }
        words
    }

    /// The program, asked `words` in this folder, with the prefix. `@1` and `@2` in a word are
    /// the commits, and a first word `in:<folder>` is where it is asked from.
    fn command<Text: AsRef<str>>(&self, words: &[Text]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ignibyte-pair"));
        command.current_dir(&self.top);
        let mut is_first = true;
        for word in words {
            let word = word.as_ref();
            if let Some(folder) = word.strip_prefix("in:") {
                command.current_dir(self.at(folder));
                continue;
            }
            let word = word
                .replace("@1", &"1".repeat(40))
                .replace("@2", &"2".repeat(40));
            command.arg(word);
            if is_first {
                command.arg("--prefix").arg(self.at("prefix"));
                is_first = false;
            }
        }
        command
    }

    /// Its exit and what it said to the error stream.
    fn ask<Text: AsRef<str>>(&self, words: &[Text]) -> Result<(Option<i32>, String), String> {
        let ran = self.command(words).output().map_err(said)?;
        let error = String::from_utf8_lossy(&ran.stderr).into_owned();
        Ok((ran.status.code(), error))
    }

    /// Asks for what must succeed.
    fn good<Text: AsRef<str>>(&self, words: &[Text]) -> Result<(), String> {
        match self.ask(words)? {
            (Some(0), _) => Ok(()),
            (code, error) => Err(format!("expected success, found {code:?}: {error}")),
        }
    }

    /// Asks for what must be refused by `word`, with every entry left as it was and nothing
    /// started.
    fn bad<Text: AsRef<str>>(&self, words: &[Text], word: &str) -> Result<(), String> {
        let mut before = Listing::new();
        listing(&self.top, &mut before)?;
        let (code, error) = self.ask(words)?;
        let mut after = Listing::new();
        listing(&self.top, &mut after)?;
        if code != Some(2) || !error.starts_with(&format!("ignibyte-pair: {word}: ")) {
            return Err(format!("expected `{word}`, found {code:?}: {error}"));
        }
        let changed: Vec<&PathBuf> = before
            .keys()
            .chain(after.keys())
            .filter(|path| before.get(*path) != after.get(*path))
            .collect();
        if changed.is_empty() {
            Ok(())
        } else {
            Err(format!("`{word}` was refused, and changed {changed:?}"))
        }
    }

    /// What was started, a line each.
    fn started(&self) -> Result<Vec<String>, String> {
        match fs::read_to_string(self.at("started")) {
            Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(said(error)),
        }
    }
}

/// Runs each of `cases` on a work of its own that `make` makes, and tells every one that is
/// not refused as it says.
fn refused(
    group: &str,
    make: fn(&str) -> Result<Work, String>,
    cases: &[Case],
) -> Result<(), String> {
    let mut faults = Vec::new();
    for (at, (name, plant, words, word)) in cases.iter().enumerate() {
        let work = make(&format!("{group}-{at}"))?;
        plant(&work).map_err(|error| format!("{name}: cannot be planted: {error}"))?;
        if let Err(fault) = work.bad(words, word) {
            faults.push(format!("{name}: {fault}"));
        }
        if !work.started()?.is_empty() {
            faults.push(format!("{name}: started {:?}", work.started()?));
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n"))
    }
}

/// What installs the first release.
const ONE: &[&str] = &[
    "install",
    "--provider",
    "one.json",
    "--tool",
    "ignibyte=one/ignibyte",
    "--tool",
    "ignibyte-gates=one/ignibyte-gates",
];

/// What asks for the generator of the project's release.
const RUN: &[&str] = &["run", "--project", "app", "--", "make"];

/// What removes the first release.
const REMOVE: &[&str] = &["remove", "--release", "@1"];

/// The SHA-256 of the document of the release `name`.
fn digest(work: &Work, name: &str) -> Result<String, String> {
    let text = fs::read(work.at(&format!("{name}.json"))).map_err(said)?;
    Ok(sha256(&text))
}

/// Leaves work on the first release in `area`, as a killed call does, and gives its folder.
fn cut(work: &Work, area: &str) -> Result<PathBuf, String> {
    let sha = digest(work, "one")?;
    let area = work.at("prefix").join(area);
    let folder = area.join(&sha);
    fs::create_dir_all(folder.join("bin")).map_err(said)?;
    for note in [
        area.join(format!("{sha}.json")),
        folder.join(format!("{sha}.json")),
    ] {
        fs::copy(work.at("one.json"), note).map_err(said)?;
    }
    fs::copy(work.at("one/ignibyte"), folder.join("bin/ignibyte")).map_err(said)?;
    Ok(folder)
}

/// The marker of a folder of releases.
const MARKER: &str = "prefix/ignibyte-releases.json";

/// What asks for the first release by its name, outside any project.
const ALONE: &[&str] = &["in:plain", "run", "--release", "@1", "--", "new"];

/// The path of a program of the first release.
fn program(work: &Work, name: &str) -> PathBuf {
    work.release("1").join("bin").join(name)
}

/// Takes the first release away by hand.
fn uninstalled(work: &Work) -> Result<(), String> {
    fs::remove_dir_all(work.release("1")).map_err(said)
}

/// Gives a program of the first release the mode `mode`.
fn mode(work: &Work, name: &str, mode: u32) -> Result<(), String> {
    fs::set_permissions(program(work, name), fs::Permissions::from_mode(mode)).map_err(said)
}

/// Makes the marker another name of a file outside, which holds `text`.
fn linked(work: &Work, text: &str) -> Result<(), String> {
    put(&work.at("theirs"), text)?;
    fs::create_dir_all(work.at("prefix")).map_err(said)?;
    fs::hard_link(work.at("theirs"), work.at(MARKER)).map_err(said)
}

/// Changes the programs that the first release's document names.
fn tools(work: &Work, change: fn(&mut Vec<Value>)) -> Result<(), String> {
    let text = fs::read_to_string(work.at("one.json")).map_err(said)?;
    let mut document: Value = serde_json::from_str(&text).map_err(said)?;
    let all = document.get_mut("tools").and_then(Value::as_array_mut);
    change(all.ok_or("the document names no programs")?);
    let text = serde_json::to_string_pretty(&document).map_err(said)?;
    put(&work.at("one.json"), &format!("{text}\n"))
}

/// Names a third program, with the build of the first.
fn third(all: &mut Vec<Value>) {
    let more = all.first().cloned().map(|mut more| {
        if let Some(name) = more.get_mut("name") {
            *name = Value::from("ignibyte-more");
        }
        more
    });
    all.extend(more);
}

/// The same in the installed document, under the name of its own bytes.
fn reinstalled(work: &Work, change: fn(&mut Vec<Value>)) -> Result<(), String> {
    let place = |work: &Work| {
        Ok(work
            .release("1")
            .join(format!("{}.json", digest(work, "one")?)))
    };
    let old: Result<PathBuf, String> = place(work);
    fs::remove_file(old?).map_err(said)?;
    tools(work, change)?;
    let new: Result<PathBuf, String> = place(work);
    fs::copy(work.at("one.json"), new?)
        .map(|_| ())
        .map_err(said)
}

/// What a first install refuses.
const TAKEN: &[Case] = &[
    (
        "another program's bytes",
        |work| swap(&work.at("one/ignibyte-gates"), "other"),
        ONE,
        "tool-differs",
    ),
    (
        "a program that is a link",
        |work| {
            fs::rename(work.at("one/ignibyte"), work.at("real")).map_err(said)?;
            symlink(work.at("real"), work.at("one/ignibyte")).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a program that is not there",
        |work| fs::remove_file(work.at("one/ignibyte")).map_err(said),
        ONE,
        "tool-missing",
    ),
    (
        "a program that was not given",
        |_| Ok(()),
        &[
            "install",
            "--provider",
            "one.json",
            "--tool",
            "ignibyte=one/ignibyte",
        ],
        "tool-missing",
    ),
    (
        "a program too many",
        |_| Ok(()),
        &[
            "install",
            "--provider",
            "one.json",
            "--tool",
            "ignibyte=one/ignibyte",
            "--tool",
            "ignibyte-gates=one/ignibyte-gates",
            "--tool",
            "reed=one/ignibyte",
        ],
        "usage",
    ),
    (
        "no build for this machine",
        |work| {
            let text = fs::read_to_string(work.at("one.json")).map_err(said)?;
            put(&work.at("one.json"), &text.replace(&host(), "elsewhere"))
        },
        ONE,
        "tool-unpinned",
    ),
    (
        "no build, and a lock of the release's own",
        |work| {
            let text = fs::read_to_string(work.at("one.json")).map_err(said)?;
            let own = format!(
                "\"at\": \"provider\",\n    \"sha256\": \"{}\"",
                "a".repeat(64)
            );
            put(
                &work.at("one.json"),
                &text
                    .replace(&host(), "elsewhere")
                    .replace("\"at\": \"project\"", &own),
            )
        },
        ONE,
        "tool-unpinned",
    ),
    (
        "a lock of the release's own",
        |work| {
            let text = fs::read_to_string(work.at("one.json")).map_err(said)?;
            let own = format!(
                "\"at\": \"provider\",\n    \"sha256\": \"{}\"",
                "a".repeat(64)
            );
            put(
                &work.at("one.json"),
                &text.replace("\"at\": \"project\"", &own),
            )
        },
        ONE,
        "usage",
    ),
    (
        "a user's folder",
        |work| put(&work.at("prefix/ignibyte"), "a user's own"),
        ONE,
        "exists",
    ),
    (
        "a file in the prefix's place",
        |work| put(&work.at("prefix"), "a user's own"),
        ONE,
        "exists",
    ),
    (
        "a link in the prefix's place",
        |work| symlink(work.at("plain"), work.at("prefix")).map_err(said),
        ONE,
        "unsafe-path",
    ),
    (
        "a dangling link in the prefix's place",
        |work| symlink(work.at("nowhere"), work.at("prefix")).map_err(said),
        ONE,
        "unsafe-path",
    ),
    (
        "a document that names the generator alone",
        |work| tools(work, |all| all.truncate(1)),
        &[
            "install",
            "--provider",
            "one.json",
            "--tool",
            "ignibyte=one/ignibyte",
        ],
        "tool-unpinned",
    ),
    (
        "a document that names the gate alone",
        |work| tools(work, |all| drop(all.remove(0))),
        &[
            "install",
            "--provider",
            "one.json",
            "--tool",
            "ignibyte-gates=one/ignibyte-gates",
        ],
        "tool-unpinned",
    ),
    (
        "a document that names a third program",
        |work| tools(work, third),
        &[
            "install",
            "--provider",
            "one.json",
            "--tool",
            "ignibyte=one/ignibyte",
            "--tool",
            "ignibyte-gates=one/ignibyte-gates",
            "--tool",
            "ignibyte-more=one/ignibyte",
        ],
        "usage",
    ),
    (
        "an empty marker",
        |work| put(&work.at(MARKER), ""),
        ONE,
        "exists",
    ),
    (
        "the beginning of a marker",
        |work| put(&work.at(MARKER), "{\n  \"schema\""),
        ONE,
        "exists",
    ),
    (
        "a marker that is another name of an empty file",
        |work| linked(work, ""),
        ONE,
        "exists",
    ),
    (
        "a marker that is another name of a file that begins so",
        |work| linked(work, "{\n"),
        ONE,
        "exists",
    ),
    (
        "a marker that is a link",
        |work| {
            put(&work.at("theirs"), "")?;
            fs::create_dir_all(work.at("prefix")).map_err(said)?;
            symlink(work.at("theirs"), work.at(MARKER)).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a marker that is a dangling link",
        |work| {
            fs::create_dir_all(work.at("prefix")).map_err(said)?;
            symlink(work.at("nowhere"), work.at(MARKER)).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
];

/// What an install refuses where releases are.
const OCCUPIED: &[Case] = &[
    (
        "a folder in the commit's place",
        |work| {
            fs::remove_dir_all(work.release("1")).map_err(said)?;
            put(&work.release("1").join("bin/ignibyte"), "a user's own")
        },
        ONE,
        "exists",
    ),
    (
        "an empty folder in the commit's place",
        |work| {
            fs::remove_dir_all(work.release("1")).map_err(said)?;
            fs::create_dir(work.release("1")).map_err(said)
        },
        ONE,
        "exists",
    ),
    (
        "a file in the commit's place",
        |work| {
            fs::remove_dir_all(work.release("1")).map_err(said)?;
            put(&work.release("1"), "a user's own")
        },
        ONE,
        "exists",
    ),
    (
        "a dangling link in the commit's place",
        |work| {
            fs::remove_dir_all(work.release("1")).map_err(said)?;
            symlink(work.at("nowhere"), work.release("1")).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a link to a sound release in the commit's place",
        |work| {
            fs::rename(work.release("1"), work.at("moved")).map_err(said)?;
            symlink(work.at("moved"), work.release("1")).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a link in the engine's place",
        |work| {
            fs::rename(work.at("prefix/reed"), work.at("moved")).map_err(said)?;
            symlink(work.at("moved"), work.at("prefix/reed")).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "another build of the same commit",
        |work| {
            swap(&work.at("one/ignibyte"), "#!/bin/sh\n")?;
            work.document("one", "1", "one.json")
        },
        ONE,
        "exists",
    ),
    (
        "an installed program that changed",
        |work| swap(&work.release("1").join("bin/ignibyte"), "other"),
        ONE,
        "tool-differs",
    ),
];

/// What asks for a release that is not to be run there.
const ASTRAY: &[Case] = &[
    (
        "the recorded release is not installed",
        uninstalled,
        RUN,
        "provider-missing",
    ),
    (
        "the recorded release is not installed, and another is named",
        uninstalled,
        &["in:app", "run", "--release", "@2", "--", "make"],
        "provider-missing",
    ),
    (
        "another release is named in a project",
        |_| Ok(()),
        &["in:app/below", "run", "--release", "@2", "--", "make"],
        "provider-differs",
    ),
    (
        "a release that is not installed is named",
        uninstalled,
        &["in:plain", "run", "--release", "@1", "--", "new"],
        "provider-missing",
    ),
    (
        "a release is named by a part of its commit",
        |_| Ok(()),
        &["in:plain", "run", "--release", "1111111", "--", "new"],
        "provider-missing",
    ),
    (
        "no project, and no release is named",
        |_| Ok(()),
        &["run", "--project", "plain", "--", "new"],
        "no-project",
    ),
    (
        "a project with no record",
        |work| fs::remove_dir_all(work.at("app/.ignibyte")).map_err(said),
        RUN,
        "unrecorded",
    ),
    (
        "a damaged record, and a release is named",
        |work| put(&work.at("app/.ignibyte/project.json"), "{}"),
        &["in:app", "run", "--release", "@1", "--", "make"],
        "malformed",
    ),
    (
        "another engine is asked for",
        |_| Ok(()),
        &["run", "--project", "app", "--engine", "rust", "--", "make"],
        "engine-differs",
    ),
    (
        "a changed lock, and a release is named",
        |work| {
            put(
                &work.at("app/reed.json"),
                &format!("{{\"reed-core\": \"{}\" }}\n", "c".repeat(40)),
            )
        },
        &["in:app", "run", "--release", "@1", "--", "make"],
        "lock-differs",
    ),
    (
        "another folder is handed on",
        |_| Ok(()),
        &["run", "--project", "app", "--", "--root", "plain", "make"],
        "usage",
    ),
    (
        "another folder is handed on in one word",
        |_| Ok(()),
        &["run", "--project", "app", "--", "make", "--root=plain"],
        "usage",
    ),
    (
        "a program it has not",
        |_| Ok(()),
        &["run", "--project", "app", "--program", "reed", "--", "make"],
        "usage",
    ),
    (
        "a program by a path",
        |_| Ok(()),
        &[
            "run",
            "--project",
            "app",
            "--program",
            "../bin/ignibyte",
            "--",
            "make",
        ],
        "usage",
    ),
    (
        "both a project and a release",
        |_| Ok(()),
        &["run", "--project", "app", "--release", "@1", "--", "make"],
        "usage",
    ),
];

/// A project of our own engine, asked with `reed`'s.
const FOREIGN: &[Case] = &[(
    "a project of our engine by its marks",
    |work| {
        let shell = "// @generated by `ignibyte make:shell` (recipe `shell`). Never edit this file: `ignibyte regenerate` rewrites it.\n";
        put(&work.at("plain/src/page/draw.rs"), shell)?;
        put(&work.at("plain/src/routes/shell.rs"), shell)
    },
    &["in:plain", "run", "--release", "@1", "--", "make"],
    "engine-differs",
)];

/// Programs and documents that changed where they lie.
const SWAPPED: &[Case] = &[
    (
        "the other release's gate",
        |work| {
            let text = fs::read_to_string(work.at("two/ignibyte-gates")).map_err(said)?;
            swap(&program(work, "ignibyte-gates"), &text)
        },
        RUN,
        "tool-differs",
    ),
    (
        "the other release's generator",
        |work| {
            let text = fs::read_to_string(work.at("two/ignibyte")).map_err(said)?;
            swap(&program(work, "ignibyte"), &text)
        },
        &[
            "run",
            "--project",
            "app",
            "--program",
            "ignibyte-gates",
            "--",
            "make",
        ],
        "tool-differs",
    ),
    (
        "one byte more",
        |work| {
            let text = fs::read_to_string(work.at("one/ignibyte-gates")).map_err(said)?;
            swap(&program(work, "ignibyte-gates"), &(text + "\n"))
        },
        &["in:plain", "run", "--release", "@1", "--", "new"],
        "tool-differs",
    ),
    (
        "no gate",
        |work| fs::remove_file(program(work, "ignibyte-gates")).map_err(said),
        RUN,
        "tool-missing",
    ),
    (
        "no programs",
        |work| fs::remove_dir_all(work.release("1").join("bin")).map_err(said),
        RUN,
        "tool-missing",
    ),
    (
        "a gate that is a link to the right bytes",
        |work| {
            fs::remove_file(program(work, "ignibyte-gates")).map_err(said)?;
            symlink(
                work.at("one/ignibyte-gates"),
                program(work, "ignibyte-gates"),
            )
            .map_err(said)
        },
        RUN,
        "unsafe-path",
    ),
    (
        "a folder of programs that is a link",
        |work| {
            fs::rename(work.release("1").join("bin"), work.at("moved")).map_err(said)?;
            symlink(work.at("moved"), work.release("1").join("bin")).map_err(said)
        },
        RUN,
        "unsafe-path",
    ),
    (
        "a gate that may not be run",
        |work| {
            fs::set_permissions(
                program(work, "ignibyte-gates"),
                fs::Permissions::from_mode(0o444),
            )
            .map_err(said)
        },
        RUN,
        "tool-differs",
    ),
    (
        "a gate and a document that agree, and were not installed",
        |work| {
            swap(&work.at("one/ignibyte-gates"), &work.script("forged"))?;
            swap(&program(work, "ignibyte-gates"), &work.script("forged"))?;
            let installed = work
                .release("1")
                .join(format!("{}.json", digest(work, "one")?));
            work.document("one", "1", "forged.json")?;
            fs::copy(work.at("forged.json"), installed)
                .map(|_| ())
                .map_err(said)
        },
        &["in:plain", "run", "--release", "@1", "--", "new"],
        "provider-differs",
    ),
    (
        "the same under a name of its own, in a project",
        |work| {
            swap(&work.at("one/ignibyte-gates"), &work.script("forged"))?;
            swap(&program(work, "ignibyte-gates"), &work.script("forged"))?;
            fs::remove_file(
                work.release("1")
                    .join(format!("{}.json", digest(work, "one")?)),
            )
            .map_err(said)?;
            work.document("one", "1", "one.json")?;
            let forged = work
                .release("1")
                .join(format!("{}.json", digest(work, "one")?));
            fs::copy(work.at("one.json"), forged)
                .map(|_| ())
                .map_err(said)
        },
        RUN,
        "provider-differs",
    ),
    (
        "a gate that only others may start",
        |work| mode(work, "ignibyte-gates", 0o401),
        RUN,
        "tool-differs",
    ),
    (
        "a generator that only its group may start",
        |work| mode(work, "ignibyte", 0o410),
        RUN,
        "tool-differs",
    ),
    (
        "an installed document that names the generator alone",
        |work| reinstalled(work, |all| all.truncate(1)),
        ALONE,
        "tool-unpinned",
    ),
    (
        "an installed document that names a third program",
        |work| reinstalled(work, third),
        ALONE,
        "usage",
    ),
];

/// What a killed install did not leave so.
const PENDING: &[Case] = &[
    (
        "a stranger's file in it",
        |work| put(&cut(work, ".pending")?.join("notes.txt"), "a user's own"),
        ONE,
        "exists",
    ),
    (
        "a stranger's program in it",
        |work| put(&cut(work, ".pending")?.join("bin/reed"), "a user's own"),
        ONE,
        "exists",
    ),
    (
        "other bytes in it",
        |work| swap(&cut(work, ".pending")?.join("bin/ignibyte"), "other"),
        ONE,
        "tool-differs",
    ),
    (
        "a link in it",
        |work| {
            symlink(
                work.at("one/ignibyte-gates"),
                cut(work, ".pending")?.join("bin/ignibyte-gates"),
            )
            .map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a dangling link in it",
        |work| {
            symlink(
                work.at("nowhere"),
                cut(work, ".pending")?.join("bin/ignibyte-gates"),
            )
            .map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a link for its programs",
        |work| {
            let folder = cut(work, ".pending")?;
            fs::rename(folder.join("bin"), work.at("moved")).map_err(said)?;
            symlink(work.at("moved"), folder.join("bin")).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a link for its folder",
        |work| {
            let folder = cut(work, ".pending")?;
            fs::rename(&folder, work.at("moved")).map_err(said)?;
            symlink(work.at("moved"), &folder).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a link for the whole place",
        |work| {
            fs::remove_dir_all(work.at("prefix/.pending")).map_err(said)?;
            symlink(work.at("plain"), work.at("prefix/.pending")).map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "a name alone, with nothing that says whose",
        |work| {
            let folder = cut(work, ".pending")?;
            fs::remove_file(folder.with_extension("json")).map_err(said)
        },
        ONE,
        "exists",
    ),
    (
        "a document that is not what its name tells",
        |work| put(&cut(work, ".pending")?.with_extension("json"), "{}"),
        ONE,
        "exists",
    ),
    (
        "a part of a program in it",
        |work| swap(&cut(work, ".pending")?.join("bin/ignibyte"), "#!/bin/sh"),
        ONE,
        "tool-differs",
    ),
    (
        "an empty program in it",
        |work| swap(&cut(work, ".pending")?.join("bin/ignibyte-gates"), ""),
        ONE,
        "tool-differs",
    ),
    (
        "a program in it that has another name",
        |work| {
            fs::hard_link(
                work.at("one/ignibyte-gates"),
                cut(work, ".pending")?.join("bin/ignibyte-gates"),
            )
            .map_err(said)
        },
        ONE,
        "unsafe-path",
    ),
    (
        "an empty document, and no folder",
        |work| {
            let folder = cut(work, ".pending")?;
            fs::remove_dir_all(&folder).map_err(said)?;
            put(&folder.with_extension("json"), "")
        },
        ONE,
        "exists",
    ),
];

/// What a killed removal did not leave so.
const REMOVING: &[Case] = &[
    (
        "a stranger's file in it",
        |work| put(&cut(work, ".removing")?.join("bin/reed"), "a user's own"),
        REMOVE,
        "exists",
    ),
    (
        "other bytes in it",
        |work| swap(&cut(work, ".removing")?.join("bin/ignibyte"), "other"),
        REMOVE,
        "tool-differs",
    ),
    (
        "a part of a program in it",
        |work| swap(&cut(work, ".removing")?.join("bin/ignibyte"), "#!/bin/sh"),
        REMOVE,
        "tool-differs",
    ),
    (
        "a dangling link in it",
        |work| {
            symlink(
                work.at("nowhere"),
                cut(work, ".removing")?.join("bin/ignibyte-gates"),
            )
            .map_err(said)
        },
        REMOVE,
        "unsafe-path",
    ),
    (
        "a name alone",
        |work| {
            let folder = cut(work, ".removing")?;
            fs::remove_file(folder.with_extension("json")).map_err(said)
        },
        REMOVE,
        "provider-missing",
    ),
    (
        "a document that is not what its name tells",
        |work| put(&cut(work, ".removing")?.with_extension("json"), "{}"),
        REMOVE,
        "provider-missing",
    ),
];

/// What a removal keeps.
const KEPT: &[Case] = &[
    (
        "a stranger's file beside its programs",
        |work| put(&work.release("1").join("bin/reed"), "a user's own"),
        REMOVE,
        "exists",
    ),
    (
        "a stranger's dangling link in it",
        |work| symlink(work.at("nowhere"), work.release("1").join("link")).map_err(said),
        REMOVE,
        "exists",
    ),
    (
        "a program that changed",
        |work| swap(&work.release("1").join("bin/ignibyte"), "someone's work"),
        REMOVE,
        "tool-differs",
    ),
    (
        "a program that is a link",
        |work| {
            fs::remove_file(work.release("1").join("bin/ignibyte")).map_err(said)?;
            symlink(
                work.at("one/ignibyte"),
                work.release("1").join("bin/ignibyte"),
            )
            .map_err(said)
        },
        REMOVE,
        "unsafe-path",
    ),
    (
        "a folder that only has the name",
        |work| {
            fs::remove_dir_all(work.release("1")).map_err(said)?;
            put(&work.release("1").join("notes.txt"), "a user's own")
        },
        REMOVE,
        "exists",
    ),
    (
        "a folder that is no folder of releases",
        |work| fs::remove_file(work.at("prefix/ignibyte-releases.json")).map_err(said),
        REMOVE,
        "exists",
    ),
    (
        "another engine's",
        |_| Ok(()),
        &["remove", "--release", "@1", "--engine", "clay"],
        "provider-missing",
    ),
    (
        "a stranger's folder where it would be taken apart",
        |work| {
            put(
                &work
                    .at("prefix/.removing")
                    .join(digest(work, "one")?)
                    .join("notes.txt"),
                "a user's own",
            )
        },
        REMOVE,
        "exists",
    ),
    (
        "a program that has another name",
        |work| fs::hard_link(program(work, "ignibyte"), work.at("theirs")).map_err(said),
        REMOVE,
        "unsafe-path",
    ),
];

#[test]
fn a_release_is_installed_whole_or_not_at_all() -> Result<(), String> {
    let work = Work::new("install")?;
    work.good(ONE)?;
    let mut before = Listing::new();
    listing(&work.at("prefix"), &mut before)?;
    work.good(ONE)?;
    let mut after = Listing::new();
    listing(&work.at("prefix"), &mut after)?;
    if before != after {
        return Err("the same release installed again wrote something".to_owned());
    }
    for program in PROGRAMS {
        let there = fs::read(work.release("1").join("bin").join(program)).map_err(said)?;
        if there != fs::read(work.at("one").join(program)).map_err(said)? {
            return Err(format!("`{program}` is not the one that was given"));
        }
    }
    refused("install", Work::new, TAKEN)?;
    refused("again", Work::both, OCCUPIED)
}

#[test]
fn only_the_release_that_is_asked_for_runs() -> Result<(), String> {
    let work = Work::both("run")?;
    let decoys = work.at("decoys");
    for program in PROGRAMS {
        swap(&decoys.join(program), &work.script("decoy"))?;
    }
    let other = work.release("2").join("bin");
    let system = Path::new("/usr/bin");
    let orders: [&[&Path]; 4] = [
        &[&decoys, system],
        &[system, &decoys],
        &[&other, &decoys, system],
        &[system],
    ];
    let asked: [(&[&str], &str, &str, &str); 5] = [
        (
            &["run", "--project", "app", "--", "make", "--about", "a b"],
            "1",
            "ignibyte",
            "app",
        ),
        (
            &[
                "run",
                "--project",
                "app/below",
                "--program",
                "ignibyte-gates",
                "--",
                "make",
            ],
            "1",
            "ignibyte-gates",
            "app",
        ),
        (
            &["in:app", "run", "--release", "@1", "--", "make"],
            "1",
            "ignibyte",
            "app",
        ),
        (
            &["in:plain", "run", "--release", "@2", "--", "new"],
            "2",
            "ignibyte",
            "plain",
        ),
        (
            &[
                "in:plain",
                "run",
                "--release",
                "@1",
                "--engine",
                "reed",
                "--",
                "new",
            ],
            "1",
            "ignibyte",
            "plain",
        ),
    ];
    let mut due = Vec::new();
    for order in orders {
        let path: Vec<String> = order.iter().map(|one| one.display().to_string()).collect();
        for (words, digit, program, folder) in asked {
            let ran = work.command(words).env("PATH", path.join(":")).output();
            let ran = ran.map_err(said)?;
            if !ran.status.success() || !ran.stdout.is_empty() || !ran.stderr.is_empty() {
                return Err(format!("{words:?}: {ran:?}"));
            }
            let name = if digit == "1" { "one" } else { "two" };
            let given: Vec<&str> = words
                .iter()
                .skip_while(|word| **word != "--")
                .skip(1)
                .copied()
                .collect();
            due.push(format!(
                "{name} {} {} {}",
                work.release(digit).join("bin").join(program).display(),
                work.at(folder).display(),
                given.join(" ")
            ));
        }
    }
    let started = work.started()?;
    if started != due {
        return Err(format!("expected {due:#?}\nfound {started:#?}"));
    }
    // Its exit is the program's.
    let (code, _) = work.ask(&["run", "--project", "app", "--", "fail"])?;
    if code != Some(7) {
        return Err(format!("expected the program's exit, 7, found {code:?}"));
    }
    refused("run", Work::both, ASTRAY)?;
    // A project with no record is run by a release of its own engine, and by no other's.
    let work = Work::both("unrecorded")?;
    fs::remove_dir_all(work.at("app/.ignibyte")).map_err(said)?;
    work.good(&["in:app", "run", "--release", "@2", "--", "make"])?;
    refused("marks", Work::both, FOREIGN)
}

#[test]
fn a_swapped_program_stops_both() -> Result<(), String> {
    refused("swapped", Work::both, SWAPPED)
}

#[test]
fn what_was_cut_short_is_finished_or_left() -> Result<(), String> {
    // As a killed install leaves it: one program there, and one not yet.
    let work = Work::both("cut-install")?;
    fs::remove_dir_all(work.release("1")).map_err(said)?;
    cut(&work, ".pending")?;
    work.good(ONE)?;
    work.good(RUN)?;
    // As a killed removal leaves it: the release out of its place, and a program gone.
    let gone = Work::both("cut-remove")?;
    fs::remove_dir_all(gone.release("1")).map_err(said)?;
    cut(&gone, ".removing")?;
    gone.good(REMOVE)?;
    for (work, area) in [(&work, ".pending"), (&gone, ".removing")] {
        let left = fs::read_dir(work.at("prefix").join(area))
            .map_err(said)?
            .count();
        if left != 0 {
            return Err(format!("`{area}` has {left} entries left"));
        }
    }
    let fresh = |name: &str| {
        let work = Work::both(name)?;
        fs::remove_dir_all(work.release("1")).map_err(said)?;
        Ok(work)
    };
    refused("pending", fresh, PENDING)?;
    refused("removing", fresh, REMOVING)
}

#[test]
fn a_release_is_taken_away_alone() -> Result<(), String> {
    let work = Work::both("remove")?;
    put(&work.at("prefix/notes.txt"), "a user's own")?;
    let mut before = Listing::new();
    listing(&work.release("2"), &mut before)?;
    // While a program of it runs, it stays.
    let mut busy = work
        .command(&["run", "--project", "app", "--", "wait"])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(said)?;
    while work.started()?.is_empty() {
        if let Some(status) = busy.try_wait().map_err(said)? {
            return Err(format!(
                "the program was over before it was asked for: {status}"
            ));
        }
    }
    let held = work.bad(REMOVE, "busy");
    if let Some(mut input) = busy.stdin.take() {
        input.write_all(b"\n").map_err(said)?;
    }
    busy.wait().map_err(said)?;
    held?;
    work.good(REMOVE)?;
    let mut after = Listing::new();
    listing(&work.release("2"), &mut after)?;
    if before != after || work.release("1").exists() || !work.at("prefix/notes.txt").exists() {
        return Err("more or less than the one release was taken away".to_owned());
    }
    work.bad(RUN, "provider-missing")?;
    work.bad(REMOVE, "provider-missing")?;
    work.good(&["in:plain", "run", "--release", "@2", "--", "new"])?;
    refused("remove", Work::both, KEPT)
}

/// What a client's hook asks before a call, from the app's folder.
const GUARD: &[&str] = &["in:app", "hook", "guard"];

/// Puts `text` in the place of the app's record.
fn rewritten(work: &Work, text: &str) -> Result<(), String> {
    put(&work.at("app/.ignibyte/project.json"), text)
}

/// The app's record, by which nothing can be proven.
const UNPROVEN: &[Case] = &[
    (
        "a release that is not installed",
        uninstalled,
        GUARD,
        "provider-missing",
    ),
    (
        "the other release's gate",
        |work| swap(&program(work, "ignibyte-gates"), &work.script("two")),
        GUARD,
        "tool-differs",
    ),
    (
        "a record that cannot be read",
        |work| rewritten(work, "{"),
        GUARD,
        "malformed",
    ),
    (
        "an empty record",
        |work| rewritten(work, ""),
        GUARD,
        "malformed",
    ),
    (
        "a record that is a link to nowhere",
        |work| {
            fs::remove_file(work.at("app/.ignibyte/project.json")).map_err(said)?;
            symlink(work.at("nowhere"), work.at("app/.ignibyte/project.json")).map_err(said)
        },
        GUARD,
        "unsafe-path",
    ),
    (
        "a record's folder that is a link to nowhere",
        |work| {
            fs::remove_dir_all(work.at("app/.ignibyte")).map_err(said)?;
            symlink(work.at("nowhere"), work.at("app/.ignibyte")).map_err(said)
        },
        GUARD,
        "unsafe-path",
    ),
    (
        "a record's folder that is a file",
        |work| {
            fs::remove_dir_all(work.at("app/.ignibyte")).map_err(said)?;
            put(&work.at("app/.ignibyte"), "")
        },
        GUARD,
        "unsafe-path",
    ),
    (
        "a record's folder with nothing in it",
        |work| fs::remove_file(work.at("app/.ignibyte/project.json")).map_err(said),
        GUARD,
        "unrecorded",
    ),
    (
        "the record of a folder above",
        |_| Ok(()),
        &["in:app/below", "hook", "guard"],
        "no-project",
    ),
];

#[test]
fn a_hook_becomes_the_recorded_pair() -> Result<(), String> {
    let work = Work::both("hook")?;
    swap(&work.at("path/ignibyte"), &work.script("decoy"))?;
    let path = format!("{}:/usr/bin:/bin", work.at("path").display());
    let mut due = Vec::new();
    for (at, event) in ["guard", "after"].iter().enumerate() {
        if at == 1 {
            // Another package, which is not the engine's: its hooks go on while it is taken in.
            let lock = format!(
                "{{\"more\": \"{}\", \"reed-core\": \"{}\"}}\n",
                "d".repeat(40),
                "c".repeat(40)
            );
            put(&work.at("app/reed.json"), &lock)?;
        }
        let ran = work
            .command(&["in:app", "hook", event])
            .env("PATH", &path)
            .output()
            .map_err(said)?;
        due.push(format!(
            "one {} {} wf {event}",
            program(&work, "ignibyte").display(),
            work.at("app").display()
        ));
        if ran.status.code() != Some(0) || work.started()? != due {
            return Err(format!(
                "expected {due:?}, found {:?}: {}",
                work.started()?,
                String::from_utf8_lossy(&ran.stderr)
            ));
        }
    }
    // What builds is still refused.
    work.bad(RUN, "lock-differs")
}

#[test]
fn a_hook_that_cannot_prove_the_pair_starts_nothing() -> Result<(), String> {
    refused("unproven", Work::both, UNPROVEN)?;
    for (at, (name, plant, words, _)) in UNPROVEN.iter().enumerate() {
        let work = Work::both(&format!("silent-{at}"))?;
        plant(&work)?;
        let words = words
            .iter()
            .map(|word| if *word == "guard" { "after" } else { word });
        let words: Vec<&str> = words.collect();
        let ran = work.command(&words).output().map_err(said)?;
        let is_silent = ran.stdout.is_empty() && ran.stderr.is_empty();
        if ran.status.code() != Some(0) || !is_silent || !work.started()?.is_empty() {
            return Err(format!(
                "{name}: once a call is over nothing is said, found {ran:?} and {:?}",
                work.started()?
            ));
        }
    }
    let work = Work::both("relative")?;
    for prefix in ["", "../prefix"] {
        let ran = Command::new(env!("CARGO_BIN_EXE_ignibyte-pair"))
            .current_dir(work.at("app"))
            .args(["hook", "guard", "--prefix", prefix])
            .output()
            .map_err(said)?;
        let error = String::from_utf8_lossy(&ran.stderr);
        if ran.status.code() != Some(2) || !error.contains("usage: ") || !work.started()?.is_empty()
        {
            return Err(format!("the prefix `{prefix}` must be refused: {ran:?}"));
        }
    }
    Ok(())
}
