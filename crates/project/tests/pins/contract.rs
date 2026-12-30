//! The program is held to every case of `fixtures/contract-1`, and the contract's text to the
//! program's words.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::fs::File;
use std::fs::Permissions;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use ignibyte_project::Known;
use ignibyte_project::Release;
use ignibyte_project::Word;
use ignibyte_project::provider;
use ignibyte_project::publish;
use serde::Deserialize;
use serde_json::Map;
use serde_json::Value;

/// This crate's folder.
const HERE: &str = env!("CARGO_MANIFEST_DIR");

/// The cases, in this crate.
const FIXTURE: &str = "fixtures/contract-1";

/// The project's file in every case.
const FILE: &str = "app/.ignibyte/project.json";

/// The most bytes a project's file has, and a release's document.
const PROJECT: usize = 64 * 1024;
const DOCUMENT: usize = 1024 * 1024;

/// The most characters a version has, and a mark's text.
const VERSION: usize = 64;
const TEXT: usize = 512;

/// The type bits of a mode.
const TYPE: u32 = 0o170_000;

/// The type bits of a normal file, and of a link.
const NORMAL: u32 = 0o100_000;
const LINK: u32 = 0o120_000;

/// Each path of a folder, and its text.
type Tree = BTreeMap<String, String>;

/// What `cases.json` holds.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contract {
    schema: String,
    trees: BTreeMap<String, Tree>,
    cases: Vec<Case>,
}

/// One case, as `CONTRACT.md` tells it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    tree: Option<String>,
    #[serde(default)]
    take: Vec<String>,
    #[serde(default)]
    put: Tree,
    #[serde(default)]
    folder: Vec<String>,
    #[serde(default)]
    link: Tree,
    #[serde(default)]
    pipe: Vec<String>,
    #[serde(default)]
    closed: Vec<String>,
    hold: Option<String>,
    call: Vec<String>,
    word: Option<String>,
    answer: Option<Map<String, Value>>,
    wrote: Option<String>,
    #[serde(default)]
    gone: Vec<String>,
}

/// `error` as a pin's.
fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The cases.
fn contract() -> Result<Contract, String> {
    let path = Path::new(HERE).join(FIXTURE).join("cases.json");
    let text = fs::read_to_string(&path).map_err(said)?;
    serde_json::from_str(&text).map_err(said)
}

/// Writes `tree` under `work`.
fn put(work: &Path, tree: &Tree) -> Result<(), String> {
    for (path, text) in tree {
        let path = work.join(path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(said)?;
        }
        fs::write(path, text).map_err(said)?;
    }
    Ok(())
}

/// Lays `case` out in the new folder `work`.
fn lay(work: &Path, case: &Case, trees: &BTreeMap<String, Tree>) -> Result<(), String> {
    let documents = work.join("documents");
    fs::create_dir_all(&documents).map_err(said)?;
    let from = Path::new(HERE).join(FIXTURE).join("documents");
    for entry in fs::read_dir(from).map_err(said)? {
        let entry = entry.map_err(said)?;
        fs::copy(entry.path(), documents.join(entry.file_name())).map_err(said)?;
    }
    if let Some(name) = &case.tree {
        put(
            work,
            trees.get(name).ok_or("a case names a tree there is not")?,
        )?;
    }
    for path in &case.take {
        fs::remove_file(work.join(path)).map_err(said)?;
    }
    put(work, &case.put)?;
    for path in &case.folder {
        fs::create_dir_all(work.join(path)).map_err(said)?;
    }
    for (path, target) in &case.link {
        symlink(target, work.join(path)).map_err(said)?;
    }
    for path in &case.pipe {
        let status = Command::new("mkfifo").arg(work.join(path)).status();
        if !status.map_err(said)?.success() {
            return Err("mkfifo failed".to_owned());
        }
    }
    for path in &case.closed {
        fs::set_permissions(work.join(path), Permissions::from_mode(0o0)).map_err(said)?;
    }
    Ok(())
}

/// What `CONTRACT.md` says a refusal leaves as it was, of each entry under `folder`.
fn seen(folder: &Path, into: &mut BTreeMap<PathBuf, String>) -> Result<(), String> {
    for entry in fs::read_dir(folder).map_err(said)? {
        let path = entry.map_err(said)?.path();
        let its = fs::symlink_metadata(&path).map_err(said)?;
        let holds = match its.mode() & TYPE {
            LINK => fs::read_link(&path).map_err(said)?.display().to_string(),
            // A closed file's bytes are told by its size and its time.
            NORMAL => format!("{:?}", fs::read(&path).ok()),
            _ => String::new(),
        };
        let told = format!(
            "{:o} {}:{} {} {}.{} {holds}",
            its.mode(),
            its.uid(),
            its.gid(),
            its.size(),
            its.mtime(),
            its.mtime_nsec()
        );
        into.insert(path.clone(), told);
        if its.is_dir() {
            seen(&path, into)?;
        }
    }
    Ok(())
}

/// The id in the file `text`.
fn id_of(text: &str) -> Result<String, String> {
    let its: Value = serde_json::from_str(text).map_err(said)?;
    its.get("id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "the file has no id".to_owned())
}

/// Runs `case` in `work`, and says what is not as it should be.
fn run(work: &Path, case: &Case) -> Result<(), String> {
    let held = match &case.hold {
        Some(folder) => {
            let folder = File::open(work.join(folder)).map_err(said)?;
            folder.try_lock().map_err(said)?;
            Some(folder)
        }
        None => None,
    };
    let mut before = BTreeMap::new();
    seen(work, &mut before)?;
    let ran = Command::new(env!("CARGO_BIN_EXE_ignibyte-project"))
        .args(&case.call)
        .current_dir(work)
        .output()
        .map_err(said)?;
    drop(held);
    let mut after = BTreeMap::new();
    seen(work, &mut after)?;
    let out = String::from_utf8_lossy(&ran.stdout);
    let error = String::from_utf8_lossy(&ran.stderr);
    if let Some(word) = &case.word {
        let start = format!("ignibyte-project: {word}: ");
        if ran.status.code() != Some(2) || !error.starts_with(&start) || !out.is_empty() {
            return Err(format!("expected {word}, found {}: {error}", ran.status));
        }
    } else if !ran.status.success() {
        return Err(format!("expected an answer, found {}: {error}", ran.status));
    }
    match &case.wrote {
        None if before != after => return Err("something was changed".to_owned()),
        None => {}
        Some(wanted) => {
            let text = fs::read_to_string(work.join(FILE)).map_err(said)?;
            if text != wanted.replace("<id>", &id_of(&text)?) {
                return Err(format!("the file is not the one expected:\n{text}"));
            }
            let written = ["app", "app/.ignibyte", FILE].map(|path| work.join(path));
            let gone: Vec<PathBuf> = case.gone.iter().map(|path| work.join(path)).collect();
            before.retain(|path, _| !written.contains(path) && !gone.contains(path));
            after.retain(|path, _| !written.contains(path));
            if before != after {
                return Err("something beside the file was changed".to_owned());
            }
        }
    }
    let Some(wanted) = &case.answer else {
        return Ok(());
    };
    let mut answer: Map<String, Value> = serde_json::from_str(&out).map_err(said)?;
    let base = fs::canonicalize(work).map_err(said)?;
    let root = answer
        .get("root")
        .and_then(Value::as_str)
        .and_then(|root| Path::new(root).strip_prefix(&base).ok())
        .ok_or("the answer's root is not in the case's folder")?;
    let root = Value::from(root.display().to_string());
    answer.insert("root".to_owned(), root);
    for (field, value) in wanted {
        if answer.get(field) != Some(value) {
            return Err(format!(
                "`{field}`: expected {value}, found {:?}",
                answer.get(field)
            ));
        }
    }
    // A reading's answer is told whole.
    let is_whole = wanted.contains_key("schema");
    if is_whole && answer.len() != wanted.len() {
        return Err("the answer has a field the contract does not name".to_owned());
    }
    Ok(())
}

#[test]
fn every_case_of_the_contract_is_answered_as_it_says() -> Result<(), String> {
    let all = contract()?;
    if all.schema != "ignibyte.project-cases/1" || all.cases.is_empty() {
        return Err("cases.json is not the contract's".to_owned());
    }
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join("contract-1");
    if top.exists() {
        fs::remove_dir_all(&top).map_err(said)?;
    }
    let mut faults = Vec::new();
    for (at, case) in all.cases.iter().enumerate() {
        let work = top.join(at.to_string());
        if case.word.is_some() == case.answer.is_some() {
            return Err(format!("{}: a case has a word or an answer", case.name));
        }
        lay(&work, case, &all.trees).map_err(|error| format!("{}: {error}", case.name))?;
        if let Err(fault) = run(&work, case) {
            faults.push(format!("{}: {fault}", case.name));
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n"))
    }
}

#[test]
fn every_word_is_in_the_contract_and_has_a_case() -> Result<(), String> {
    let ours: BTreeSet<String> = Word::ALL
        .iter()
        .map(|word| word.as_str().to_owned())
        .collect();
    let text = fs::read_to_string(Path::new(HERE).join("CONTRACT.md")).map_err(said)?;
    let (_, table) = text
        .split_once("| Word | Means |")
        .ok_or("CONTRACT.md has no table of words")?;
    let told: BTreeSet<String> = table
        .lines()
        .skip(1)
        .take_while(|line| line.starts_with('|'))
        .filter_map(|line| line.split('`').nth(1))
        .map(str::to_owned)
        .collect();
    let shown: BTreeSet<String> = contract()?
        .cases
        .into_iter()
        .filter_map(|case| case.word)
        .collect();
    if ours == told && ours == shown {
        Ok(())
    } else {
        Err(format!(
            "the program's words are {ours:?}, the contract's {told:?}, and the cases' {shown:?}"
        ))
    }
}

/// Makes a document by the program, from `arguments`, at the new file `name`.
fn make(name: &str, arguments: &[&str]) -> Result<PathBuf, String> {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if out.exists() {
        fs::remove_file(&out).map_err(said)?;
    }
    let ran = Command::new(env!("CARGO_BIN_EXE_ignibyte-project"))
        .arg("provider")
        .args(arguments)
        .arg("--out")
        .arg(&out)
        .current_dir(HERE)
        .output()
        .map_err(said)?;
    if ran.status.success() {
        Ok(out)
    } else {
        Err(String::from_utf8_lossy(&ran.stderr).into_owned())
    }
}

#[test]
fn a_release_is_told_from_its_own_bytes() -> Result<(), String> {
    let all = contract()?;
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("release");
    put(
        &work,
        all.trees.get("clay").ok_or("there is no tree `clay`")?,
    )?;
    let build = format!("ignibyte={}", work.join("other/ignibyte").display());
    let lock = work.join("clay-home/clay.lock.json").display().to_string();
    let profile = format!("{FIXTURE}/profiles/clay.toml");
    let revision = "c".repeat(40);
    let out = make(
        "clay-1.json",
        &[
            "--profile",
            &profile,
            "--revision",
            &revision,
            "--lock",
            &lock,
            "--build",
            &build,
            "--target",
            "linux-x86_64",
        ],
    )?;
    let wanted = Path::new(HERE).join(FIXTURE).join("documents/clay-1.json");
    if fs::read(out).map_err(said)? == fs::read(wanted).map_err(said)? {
        Ok(())
    } else {
        Err("the document made is not `documents/clay-1.json`".to_owned())
    }
}

#[test]
fn the_trial_has_the_marks_and_the_packages_of_the_rust_engine() -> Result<(), String> {
    let revision = "0".repeat(40);
    let lock = "../../trial/Cargo.lock";
    let profile = "profiles/rust.toml";
    let out = make(
        "rust.json",
        &[
            "--profile",
            profile,
            "--revision",
            &revision,
            "--lock",
            lock,
        ],
    )?;
    let known = Known::open(&out).map_err(said)?;
    if known.provider.lock.packages.is_empty() {
        return Err("no package of the engine's was found in the trial's lock".to_owned());
    }
    let trial = Path::new(HERE).join("../../trial");
    let catalog = fs::read_to_string(Path::new(HERE).join("catalog.json")).map_err(said)?;
    let catalog: Value = serde_json::from_str(&catalog).map_err(said)?;
    let marks = serde_json::to_value(&known.provider.marks).map_err(said)?;
    if catalog.pointer("/engines/0/marks") != Some(&marks) {
        return Err(
            "catalog.json and profiles/rust.toml have other marks; make them one".to_owned(),
        );
    }
    for mark in known.provider.marks.iter().flatten() {
        let text = fs::read_to_string(trial.join(&mark.path)).map_err(said)?;
        if text.lines().next() != mark.first_line.as_deref() {
            return Err(format!(
                "trial/{} does not begin as profiles/rust.toml says; correct the profile",
                mark.path
            ));
        }
    }
    Ok(())
}

/// Runs the program in `work`.
fn ask(work: &Path, arguments: &[&str]) -> Result<(bool, String), String> {
    let ran = Command::new(env!("CARGO_BIN_EXE_ignibyte-project"))
        .args(arguments)
        .current_dir(work)
        .output()
        .map_err(said)?;
    let error = String::from_utf8_lossy(&ran.stderr).into_owned();
    if ran.status.success() || ran.status.code() == Some(2) {
        Ok((ran.status.success(), error))
    } else {
        Err(format!("found {}: {error}", ran.status))
    }
}

/// The profile of a fictional engine with a tool for each of `versions`, by its length, and
/// a mark for each of `marks`, by the length of its text.
fn profile(versions: &[usize], marks: &[usize]) -> String {
    let mut text = "engine = \"reed\"\nname = \"reed-kit\"\n".to_owned();
    for (at, length) in versions.iter().enumerate() {
        let version = "1".repeat(*length);
        text += &format!("[[tool]]\nname = \"t{at:05}\"\nversion = \"{version}\"\n");
    }
    text +=
        "[lock]\nat = \"provider\"\npath = \"reed.json\"\nformat = \"pins\"\nfamily = [\"*\"]\n";
    for length in marks {
        let line = "r".repeat(*length);
        text += &format!("[[marks]]\nall = [{{ path = \"reed.txt\", first_line = \"{line}\" }}]\n");
    }
    text
}

/// Lengths of 1 to `most` for as many items that `spare` bytes are used up, when an item
/// takes `each` bytes with a length of 1.
fn lengths(spare: usize, each: usize, most: usize) -> Vec<usize> {
    let full = each + most - 1;
    let mut lengths = vec![most; spare / full];
    let mut rest = spare % full;
    // Too little for one more item: take one back, and part what it had in two.
    if rest > 0 && rest < each {
        lengths.pop();
        rest += full;
        let first = (rest - each).min(full);
        lengths.push(first + 1 - each);
        rest -= first;
    }
    if rest > 0 {
        lengths.push(rest + 1 - each);
    }
    lengths
}

/// The size of the document made from `text`, by the library, which writes nothing.
fn document(work: &Path, text: &str) -> Result<Result<String, String>, String> {
    let from = work.join("profile.toml");
    fs::write(&from, text).map_err(said)?;
    let revision = "e".repeat(40);
    Ok(provider(&Release {
        profile: &from,
        revision: &revision,
        lock: &work.join("reed.json"),
        builds: &[],
        target: "linux-x86_64",
    })
    .map_err(said))
}

/// A new folder `name` with a release's lock in it.
fn fresh(name: &str) -> Result<PathBuf, String> {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if work.exists() {
        fs::remove_dir_all(&work).map_err(said)?;
    }
    fs::create_dir_all(&work).map_err(said)?;
    let pins = format!("{{\"reed\": \"{}\"}}\n", "d".repeat(40));
    fs::write(work.join("reed.json"), pins).map_err(said)?;
    Ok(work)
}

#[test]
fn a_release_is_written_only_when_a_reader_takes_it() -> Result<(), String> {
    let work = fresh("large-release")?;
    let size = |marks: &[usize]| -> Result<usize, String> {
        Ok(document(&work, &profile(&[1], marks))??.len())
    };
    let (one, two) = (size(&[1])?, size(&[1, 1])?);
    let mut marks = vec![1];
    marks.extend(lengths(DOCUMENT - one, two - one, TEXT));
    let make = |out: &str| {
        let revision = "e".repeat(40);
        let from = [
            "provider",
            "--profile",
            "profile.toml",
            "--lock",
            "reed.json",
        ];
        let to = ["--revision", &revision, "--out", out];
        ask(&work, &[&from[..], &to[..]].concat())
    };
    let whole = document(&work, &profile(&[1], &marks))??;
    let (is_made, error) = make("whole.json")?;
    let read = Known::open(&work.join("whole.json")).map_err(said)?;
    if !is_made || whole.len() != DOCUMENT || read.provider.marks.len() != marks.len() {
        return Err(format!(
            "{} bytes were not written and read: {error}",
            whole.len()
        ));
    }
    // One byte more, by the library and by the program, to a new file and to one that is there.
    let refused = document(&work, &profile(&[2], &marks))?;
    let mut before = BTreeMap::new();
    seen(&work, &mut before)?;
    let over = whole + " ";
    let published = publish(&work.join("over.json"), &over).map_err(said);
    let (is_made, error) = make("over.json")?;
    let mut after = BTreeMap::new();
    seen(&work, &mut after)?;
    let is_large = |said: &str| said.contains("unsafe-path: ") && said.contains("no reader takes");
    let is_refused = refused.is_err_and(|error| is_large(&error))
        && published.is_err_and(|error| is_large(&error))
        && !is_made
        && is_large(&error);
    if is_refused && before == after {
        Ok(())
    } else {
        Err(format!(
            "a document over the limit was not refused whole: {error}"
        ))
    }
}

#[test]
fn a_project_is_recorded_only_when_a_reader_takes_it() -> Result<(), String> {
    let work = fresh("large-project")?;
    let record = |name: &str, versions: &[usize]| -> Result<(bool, String), String> {
        let text = document(&work, &profile(versions, &[1]))??;
        fs::write(work.join("release.json"), text).map_err(said)?;
        fs::create_dir(work.join(name)).map_err(said)?;
        ask(&work, &["record", name, "--provider", "release.json"])
    };
    let size = |name: &str| fs::metadata(work.join(name).join(".ignibyte/project.json"));
    let bytes = |name: &str| -> Result<usize, String> {
        usize::try_from(size(name).map_err(said)?.len()).map_err(said)
    };
    record("one", &[1])?;
    record("two", &[1, 1])?;
    let (one, two) = (bytes("one")?, bytes("two")?);
    let mut versions = vec![1];
    versions.extend(lengths(PROJECT - one, two - one, VERSION));
    let (is_made, error) = record("whole", &versions)?;
    if !is_made || bytes("whole")? != PROJECT {
        return Err(format!("the largest project was not recorded: {error}"));
    }
    let (is_read, error) = ask(&work, &["read", "whole", "--provider", "release.json"])?;
    if !is_read {
        return Err(format!("the largest project was not read: {error}"));
    }
    // One byte more: the first tool's version has one digit, and now two.
    if let Some(first) = versions.first_mut() {
        *first = 2;
    }
    let (is_made, error) = record("over", &versions)?;
    let left = fs::read_dir(work.join("over")).map_err(said)?.count();
    if !is_made && error.contains(": unsafe-path: ") && left == 0 {
        Ok(())
    } else {
        Err(format!(
            "a project over the limit left {left} entries: {error}"
        ))
    }
}
