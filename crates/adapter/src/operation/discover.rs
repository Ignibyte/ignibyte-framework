//! What there is: the releases, or one project, its programs, its lock and its hooks. It starts
//! nothing but the release's own `--help`, when that is asked for.

use std::path::Path;

use ignibyte_pair::Pair;
use ignibyte_pair::Prefix;
use ignibyte_pair::Release;
use ignibyte_pair::hooked;
use ignibyte_pair::resolve;
use ignibyte_project::recorded;
use ignibyte_project::within;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use crate::fault::Fault;
use crate::fault::Word;
use crate::report::Effect;
use crate::report::Report;
use crate::request::Request;
use crate::request::operations;
use crate::request::usage;
use crate::run;
use crate::site;
use crate::site::ENGINE;
use crate::site::GENERATOR;
use crate::surroundings::Surroundings;

/// Each client whose hooks an app has, and their file.
const CLIENTS: [(&str, &str); 2] = [
    ("claude-code", ".claude/settings.json"),
    ("codex", ".codex/hooks.json"),
];

/// How a hook asks the front door, which proves the record.
const BY_RECORD: &str = "\"$IGNIBYTE_PAIR\" hook ";

/// How every hook of the recipe asks, or asks when there is no record.
const BY_PATH: &str = "ignibyte wf ";

/// The most bytes of a file of hooks that are read.
const MOST: u64 = 1024 * 1024;

/// `discover`.
pub(super) fn run(prefix: &Path, request: &Request, report: &mut Report) -> Result<(), Fault> {
    if let Some(engine) = &request.engine {
        site::ours(engine)?;
    }
    let mut found = Map::new();
    found.insert("operations".to_owned(), operations().collect());
    let pair = if let Some(project) = &request.project {
        Some(one(prefix, project, &mut found, report)?)
    } else if let Some(release) = &request.release {
        // The root of the file system is in no project.
        let pair = resolve(prefix, Path::new("/"), Some(release), Some(ENGINE))?;
        found.insert("release".to_owned(), told(&pair.release));
        Some(pair)
    } else {
        found.insert("releases".to_owned(), releases(prefix)?);
        None
    };
    if let Some(words) = &request.help {
        let pair = pair.as_ref().ok_or_else(|| {
            usage("`help` is a release's own; give its `release`, or a `project` it is of")
        })?;
        found.insert("help".to_owned(), help(pair, words, report)?.into());
    }
    if request.prerequisites.unwrap_or_default() {
        // With no project, the toolchain that answers anywhere.
        let folder = pair
            .as_ref()
            .map_or(Path::new("/"), |pair| pair.folder.as_path());
        let tools = Surroundings::of(/* is_offline */ true, folder).told(folder, report);
        found.insert("prerequisites".to_owned(), tools);
    }
    report.result(Value::Object(found));
    Ok(())
}

/// The programs of `release`, which were held to its document.
fn programs(release: &Release) -> Value {
    let all = release.programs().into_iter();
    all.map(
        |(name, path)| json!({ "name": name, "path": path, "sha256": site::sha256(release, name) }),
    )
    .collect()
}

/// What is said of `release`, whose programs were held to it.
fn told(release: &Release) -> Value {
    json!({
        "engine": release.known.provider.engine,
        "revision": release.known.provider.revision,
        "document": release.known.sha256,
        "programs": programs(release),
        "fault": null,
    })
}

/// Every release in `prefix` of this engine, and each folder there that is not trusted.
fn releases(prefix: &Path) -> Result<Value, Fault> {
    let (sound, unsound) = Prefix::open(prefix)?.releases()?;
    let ours = sound
        .iter()
        .filter(|one| one.known.provider.engine == ENGINE);
    let whole = ours.map(|one| match one.prove() {
        Ok(()) => told(one),
        Err(refusal) => {
            let its = &one.known.provider;
            json!({
                "engine": its.engine,
                "revision": its.revision,
                "document": one.known.sha256,
                "programs": [],
                "fault": refusal.to_string(),
            })
        }
    });
    let whole: Vec<Value> = whole.collect();
    let unsound: Vec<Value> = unsound
        .iter()
        .map(|one| json!({ "path": one.path, "fault": one.why.to_string() }))
        .collect();
    Ok(json!({ "installed": whole, "unsound": unsound }))
}

/// The project of the folder `start`. A lock that changed is told and refuses nothing here.
fn one(
    prefix: &Path,
    start: &Path,
    found: &mut Map<String, Value>,
    report: &mut Report,
) -> Result<Pair, Fault> {
    let known = site::known(prefix)?;
    let reading = site::reading(start, &known, recorded)?;
    site::ours(&reading.engine)?;
    let pair = hooked(prefix, &reading.root)?;
    report.of(&reading);
    let lock = site::lock(&reading.root, &pair.release.known, &reading);
    found.insert("programs".to_owned(), programs(&pair.release));
    found.insert("lock".to_owned(), lock);
    found.insert("hooks".to_owned(), hooks(&reading.root));
    Ok(pair)
}

/// By what each client's hooks in the app at `root` find their program. It is read from their
/// words; whether they are the recipe's is what `check` holds.
pub(super) fn hooks(root: &Path) -> Value {
    let clients = CLIENTS.iter();
    clients
        .map(|(client, file)| json!({ "client": client, "file": file, "by": by(root, file) }))
        .collect()
}

/// `record`, `path`, `mixed`, `none` or `unreadable`. A file behind a link, its folder's or its
/// own, may be another app's: it is not opened, and is `unreadable`.
fn by(root: &Path, file: &str) -> &'static str {
    let read = match within(root, file, MOST) {
        Ok(Some(read)) => read,
        Ok(None) => return "none",
        Err(_) => return "unreadable",
    };
    let Ok(text) = serde_json::from_slice::<Value>(&read) else {
        return "unreadable";
    };
    let mut commands = Vec::new();
    collect(&text, &mut commands);
    let ours: Vec<bool> = commands
        .iter()
        .filter(|command| command.contains(BY_PATH) || command.contains(BY_RECORD))
        .map(|command| command.contains(BY_RECORD))
        .collect();
    match (ours.contains(&true), ours.contains(&false)) {
        (true, true) => "mixed",
        (true, false) => "record",
        (false, true) => "path",
        (false, false) => "none",
    }
}

/// Every `command` in `value`, at any depth.
fn collect<'value>(value: &'value Value, into: &mut Vec<&'value str>) {
    match value {
        Value::Object(its) => {
            for (name, one) in its {
                match one.as_str() {
                    Some(command) if name == "command" => into.push(command),
                    _ => collect(one, into),
                }
            }
        }
        Value::Array(all) => {
            for one in all {
                collect(one, into);
            }
        }
        _ => {}
    }
}

/// The help of the command `words` of the release, word for word.
fn help(pair: &Pair, words: &[String], report: &mut Report) -> Result<String, Fault> {
    let is_word = |word: &String| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || matches!(c, '-' | ':'))
    };
    if !words.iter().all(is_word) {
        return Err(usage(
            "`help` is the words of a command, as `make:page` or `wf` and `start`",
        ));
    }
    let mut arguments = words.to_vec();
    arguments.push("--help".to_owned());
    let surroundings = Surroundings::of(/* is_offline */ true, &pair.folder);
    let ran = site::generator(
        pair,
        &arguments,
        &surroundings,
        report,
        Effect::Read,
        run::document,
    )?;
    if ran.is_good() {
        Ok(ran.text)
    } else {
        Err(Fault::new(
            Word::Failed,
            format!("`{GENERATOR} {}` has no help", words.join(" ")),
        ))
    }
}
