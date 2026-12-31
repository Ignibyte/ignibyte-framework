//! `ignibyte-parity trial`, as far as it can be held with no docker: whose a copy is, what
//! its container is created with, what it starts from, and what is kept of it.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use ignibyte_parity::Error;
use ignibyte_parity::manifest::Manifest;
use ignibyte_parity::trial::changed::Changed;
use ignibyte_parity::trial::fixture::Files;
use ignibyte_parity::trial::fixture::Fixture;
use ignibyte_parity::trial::instance;
use ignibyte_parity::trial::mail;
use ignibyte_parity::trial::owned;
use ignibyte_parity::trial::owned::Act;
use ignibyte_parity::trial::owned::Place;
use ignibyte_parity::trial::owned::Process;
use ignibyte_parity::trial::owned::Record;
use ignibyte_parity::trial::owned::Seen;
use ignibyte_parity::trial::owned::Verdict;
use ignibyte_parity::trial::process;
use ignibyte_parity::trial::process::Signal;
use ignibyte_parity::trial::round;
use ignibyte_parity::trial::round::Probe;
use ignibyte_parity::trial::round::Report;
use ignibyte_parity::trial::round::Rows;
use ignibyte_parity::trial::scan;
use ignibyte_parity::trial::snapshot::Snapshot;
use ignibyte_parity::trial::snapshot::Stored;
use serde::Deserialize;
use serde_json::Value;

use crate::support;

/// The digest of each fixture, which the results of a comparison name.
const FIXTURES: [(&str, &str); 2] = [
    (
        "trial-1",
        "811b9c59b94439b0e275de1de58888db98f43c813d6bc6637c7eb771f8f89eb5",
    ),
    (
        "trial-2",
        "73a5783771efefd7716b9e7c7d2dec06745414f5fc465c2cbf5f23d23945408e",
    ),
];

/// A commit whose app is of Laravel Rust 0.4.0, and what its next one has for its manifest,
/// which no checkout has any more: mode, SHA-256 and object.
const MOVED: (&str, [&str; 3]) = (
    "380c652a12fe63f5798a846a98546820a8f475ff",
    [
        "100644",
        "2b0f8608029eebc9d14767ba672016194455106fff0c6b4010669d8c1af84249",
        "dcc52343312d45e1c54628ea07d99653a861cc15",
    ],
);

/// The variable that makes the pin of the environment the caller it plants.
const CALLER: &str = "PARITY_PLANTED_CALLER";

/// What a copy's record and the world say of it, and where it must be.
#[derive(Debug, Deserialize)]
struct Planted {
    place: Place,
    record: Record,
    seen: Seen,
}

/// One case: what is changed in the whole one, and what each act is answered.
#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    set: BTreeMap<String, Value>,
    gives: BTreeMap<String, String>,
}

/// The planted file `name`.
fn planted(name: &str) -> Result<String, String> {
    support::text(&Path::new(support::CRATE).join("planted/trial").join(name))
}

/// The JSON in the planted file `name`.
fn json<T: serde::de::DeserializeOwned>(name: &str) -> Result<T, String> {
    serde_json::from_str(&planted(name)?).map_err(|error| format!("{name}: {error}"))
}

/// The fixture.
fn trial() -> Result<Fixture, String> {
    named("trial-1")
}

/// The fixture `name`.
fn named(name: &str) -> Result<Fixture, String> {
    Fixture::named(name).map_err(|error| error.to_string())
}

/// The app of the fixture.
fn app(fixture: &Fixture) -> Result<Files, String> {
    let root = Path::new(support::CRATE).join("../..");
    fixture.app(&root).map_err(|error| error.to_string())
}

/// What `act` is answered for `case`, in the words of the planted cases.
fn answered(case: &Value, act: &str) -> Result<String, String> {
    let act: Act = serde_json::from_value(Value::String(act.to_owned()))
        .map_err(|error| format!("{act}: {error}"))?;
    // A record or an answer that cannot be read is refused before any fact is asked.
    let Ok(case) = serde_json::from_value::<Planted>(case.clone()) else {
        return Ok("refused: it cannot be read".to_owned());
    };
    Ok(
        match owned::judge(&case.place, &case.record, &case.seen, act) {
            Err(fault) => format!("refused: {fault}"),
            Ok(Verdict::Owned(target)) if target.is_running() => "owned, running".to_owned(),
            Ok(Verdict::Owned(_)) => "owned, not running".to_owned(),
            Ok(Verdict::Adopt { id, .. }) => format!("adopt {id}"),
            Ok(Verdict::Bare) => "bare".to_owned(),
            Ok(Verdict::Absent) => "absent".to_owned(),
        },
    )
}

#[test]
fn what_may_be_done_to_a_copy_is_as_planted() -> Result<(), String> {
    let whole: Value = json("whole.json")?;
    let cases: Vec<Case> = json("faults.json")?;
    let mut wrong = Vec::new();
    for case in &cases {
        let mut changed = whole.clone();
        for (at, value) in &case.set {
            let place = changed
                .pointer_mut(at)
                .ok_or_else(|| format!("{}: the whole case has no {at}", case.name))?;
            *place = value.clone();
        }
        for (act, expected) in &case.gives {
            let found = answered(&changed, act)?;
            if found != *expected {
                wrong.push(format!(
                    "{}, {act}: expected `{expected}`, found `{found}`",
                    case.name
                ));
            }
        }
    }
    none(&wrong)
}

/// Each place in `value` that holds no other, by its pointer.
fn leaves(value: &Value, at: &str, found: &mut Vec<String>) {
    let named: Vec<(String, &Value)> = match value {
        Value::Object(all) => all
            .iter()
            .map(|(name, one)| (name.replace('/', "~1"), one))
            .collect(),
        Value::Array(all) => all
            .iter()
            .enumerate()
            .map(|(place, one)| (place.to_string(), one))
            .collect(),
        _ => {
            found.push(at.to_owned());
            return;
        }
    };
    for (name, one) in named {
        leaves(one, &format!("{at}/{name}"), found);
    }
}

#[test]
fn a_fact_that_is_wrong_or_missing_alone_is_refused() -> Result<(), String> {
    // What a copy starts from and its clock are its own to say, and nothing tells of them. How
    // many of its recorded processes run is no fault, nor what a ready copy's app has.
    let own = [
        "/record/start",
        "/record/clock/stopped",
        "/seen/running",
        "/seen/live/tables",
        "/seen/live/users",
    ];
    let whole: Value = json("whole.json")?;
    let mut all = Vec::new();
    leaves(&whole, "", &mut all);
    let mut wrong = Vec::new();
    for at in all.iter().filter(|at| !own.contains(&at.as_str())) {
        let value = whole.pointer(at).cloned().unwrap_or_default();
        let other = match &value {
            Value::String(text) => Value::String(format!("{text}0")),
            Value::Bool(is_so) => Value::Bool(!is_so),
            Value::Number(number) => Value::from(number.as_u64().unwrap_or(0) + 1),
            _ => return Err(format!("{at}: the pin cannot change it")),
        };
        for (how, changed) in [("wrong", other), ("missing", Value::Null)] {
            let mut case = whole.clone();
            if let Some(place) = case.pointer_mut(at) {
                *place = changed;
            }
            for act in ["write", "remove"] {
                let found = answered(&case, act)?;
                if !found.starts_with("refused: ") {
                    wrong.push(format!("{at} is {how}, {act}: found `{found}`"));
                }
            }
        }
    }
    none(&wrong)
}

#[test]
fn a_container_is_created_and_asked_for_as_committed() -> Result<(), String> {
    let whole: Planted = json("whole.json")?;
    let mut text = instance::creation(&whole.place, &whole.record.label).join("\n");
    text.push_str("\n\n");
    text.push_str(&instance::template().replace(",\"", ",\n\""));
    text.push('\n');
    let path = Path::new(support::CRATE).join("golden/trial/container.txt");
    support::held(&path, &text)
}

#[test]
fn a_process_is_given_nothing_of_its_callers() -> Result<(), String> {
    if env::var_os(CALLER).is_some() {
        let settings = process::settings(Path::new("/copy/home"), Path::new("/copy/tmp"), "UTC");
        let printed = support::answer(process::command(
            Path::new("/usr/bin/env"),
            &settings,
            Path::new("/"),
        ))?;
        for line in printed.done()?.said.lines() {
            println!("given {line}");
        }
        return Ok(());
    }
    let program = env::current_exe().map_err(|error| error.to_string())?;
    let mut caller = Command::new(program);
    caller
        .args([
            "--exact",
            "trial::a_process_is_given_nothing_of_its_callers",
            "--nocapture",
        ])
        .env(CALLER, "1")
        .env(
            "DATABASE_URL",
            "postgres://planted@localhost/fictional_ledger",
        )
        .env("SCENARIO_DATABASE_URL", "postgres://planted@localhost/x")
        .env("PGPASSWORD", "planted")
        .env("PGHOST", "planted")
        .env("DOCKER_HOST", "tcp://planted")
        .env("npm_config_registry", "http://planted")
        .env("CARGO_HOME", "/planted")
        .env("TZ", "Europe/Paris")
        .env("HOME", "/planted");
    let said = support::answer(caller)?.done()?.said;
    let mut found: Vec<&str> = said
        .lines()
        .filter_map(|line| line.split_once("given ").map(|(_, given)| given))
        .collect();
    found.sort_unstable();
    let expected = [
        "HOME=/copy/home",
        "LANG=C.UTF-8",
        "PATH=/usr/local/bin:/usr/bin:/bin",
        "TMPDIR=/copy/tmp",
        "TZ=UTC",
    ];
    if found == expected {
        Ok(())
    } else {
        Err(format!("it must be given {expected:?}, and was {found:?}"))
    }
}

#[test]
fn a_fixture_says_what_its_app_holds() -> Result<(), String> {
    for (name, _) in FIXTURES {
        says_what_its_app_holds(&named(name)?).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

/// Holds `fixture` to its app, and to a migration, a seed and a clock that are planted there.
fn says_what_its_app_holds(fixture: &Fixture) -> Result<(), String> {
    let mut app = app(fixture)?;
    none(&fixture.faults(&app))?;
    let plants = [
        (
            "trial/database/migrations/2099_01_01_000000_planted.rs",
            "tx.query(\"UPDATE notes SET updated_at = CURRENT_TIMESTAMP\")",
            "asks the database for the time",
        ),
        (
            "trial/src/planted.rs",
            "let now = SystemTime::now();",
            "reads the host's clock",
        ),
        (
            "trial/seeds/planted.seed.toml",
            "",
            "its seeds are not the ones the fixture names",
        ),
    ];
    for (path, text, says) in plants {
        app.insert(path.to_owned(), text.as_bytes().to_vec());
        let found = fixture.faults(&app);
        app.remove(path);
        if !found.iter().any(|fault| fault.contains(says)) {
            return Err(format!("{path} must be told as `{says}`; found {found:?}"));
        }
    }
    let source = &fixture.settle.source;
    if app.remove(source).is_none() || fixture.faults(&app).is_empty() {
        return Err(format!("the commit with no {source} must be told"));
    }
    Ok(())
}

#[test]
fn the_digest_is_of_every_input() -> Result<(), String> {
    for (name, digest) in FIXTURES {
        its_digest_is_of_every_input(&named(name)?, digest)
            .map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

/// Holds `fixture` to `digest`, and its digest to each file its inputs name.
fn its_digest_is_of_every_input(fixture: &Fixture, digest: &str) -> Result<(), String> {
    let mut app = app(fixture)?;
    let altered = fixture.altered(&app);
    if !altered.is_empty() {
        return Err(format!(
            "inputs.sha256 has another digest of {altered:?}; when the change is meant, write \
             it again with sha256sum"
        ));
    }
    let first = fixture.inputs();
    let start: Snapshot = serde_json::from_str(fixture.start_state())
        .map_err(|error| format!("start.json: {error}"))?;
    let expected = (first.as_str(), digest);
    let found = (start.inputs.sha256.as_str(), &*fixture.digest());
    if expected != found {
        return Err(format!(
            "start.json and this pin must name {found:?}, and are of {expected:?}; when the \
             change is meant, make a seeded copy and commit its snapshot"
        ));
    }
    let seeds = fixture
        .seeds
        .iter()
        .flat_map(|one| [&one.spec, &one.seeder]);
    let laid = fixture.changed.iter().map(|one| &one.path);
    let laid = laid.filter(|path| path.starts_with("trial/") && !fixture.locks.contains(path));
    let paths = fixture.migrations.iter().chain(&fixture.locks);
    for path in paths.chain(seeds).chain(laid) {
        let bytes = app.get_mut(path).ok_or_else(|| format!("no {path}"))?;
        bytes.push(b'\n');
        let changed = fixture.altered(&app);
        let bytes = app.remove(path).unwrap_or_default();
        let missing = fixture.altered(&app);
        app.insert(path.clone(), bytes);
        app.get_mut(path).map(Vec::pop);
        if [&changed, &missing] != [&vec![path.clone()]; 2] {
            return Err(format!(
                "{path} with one byte more, and gone, must be told alone; found {changed:?} \
                 and {missing:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn a_run_is_of_the_very_manifest_its_fixture_was_built_with() -> Result<(), String> {
    let folder = support::scratch("very-manifest")?;
    let read = |path: &Path| Manifest::read(path).map_err(|error| error.to_string());
    for (name, _) in FIXTURES {
        let fixture = named(name)?;
        let own = read(
            &Path::new(support::CRATE)
                .join("../..")
                .join(fixture.manifest()),
        )?;
        // Planted: the same paths, and one listed file with other bytes, sealed again.
        let mut planted = own.manifest.clone();
        let entry = planted
            .repositories
            .iter_mut()
            .flat_map(|repository| &mut repository.groups)
            .filter(|group| group.name == "browser")
            .flat_map(|group| &mut group.files)
            .next()
            .ok_or("the manifest lists no browser file")?;
        entry.sha256 = "0".repeat(64);
        let path = folder.join(format!("{name}.json"));
        support::put(&path, &planted.sealed()?.text())?;
        let planted =
            read(&path).map_err(|error| format!("the planted one is no manifest: {error}"))?;
        if !fixture.is_its_manifest(&own.sha256) || fixture.is_its_manifest(&planted.sha256) {
            return Err(format!(
                "{name} must take its own manifest, whole, and no other"
            ));
        }
    }
    Ok(())
}

#[test]
fn a_file_laid_over_the_commit_is_taken_only_as_it_is_named() -> Result<(), String> {
    let root = Path::new(support::CRATE).join("../..");
    let whole = named("trial-2")?;
    let first = whole.changed.first().ok_or("it lays no file over")?;
    let with = |path: &str| Changed {
        path: path.to_owned(),
        ..first.clone()
    };
    let other = "0".repeat(64);
    let nowhere = "0".repeat(40);
    let plants = [
        (with("../trial/Cargo.toml"), "is no plain path"),
        (with("/etc/hostname"), "is no plain path"),
        (with("trial/./Cargo.toml"), "is no plain path"),
        (with("trial//Cargo.toml"), "is no plain path"),
        (with(""), "is no plain path"),
        (first.clone(), "is named twice"),
        (with(&first.path.to_uppercase()), "is named twice"),
        (
            Changed {
                mode: "120000".to_owned(),
                ..with("trial/planted")
            },
            "has a mode that is not laid",
        ),
        (
            Changed {
                mode: "100755".to_owned(),
                ..with("trial/planted")
            },
            "has a mode that is not laid",
        ),
        (with("bin/gate.sh"), "has another mode in the commit"),
        (with("trial/Cargo.toml/planted"), "is under"),
        (with("trial/entities"), "is a folder there"),
        (
            Changed {
                blob: "HEAD".to_owned(),
                ..with("trial/planted")
            },
            "has no whole digest and object",
        ),
        (
            Changed {
                blob: first.blob.to_uppercase(),
                ..with("trial/planted")
            },
            "has no whole digest and object",
        ),
        (
            Changed {
                blob: nowhere.clone(),
                ..with("trial/planted")
            },
            "Git has no such object",
        ),
        (
            Changed {
                sha256: other,
                blob: nowhere,
                ..with("trial/look.toml")
            },
            "Git has no such object",
        ),
    ];
    let mut wrong = Vec::new();
    for (plant, says) in plants {
        let mut fixture = whole.clone();
        let name = format!("{plant:?}");
        fixture.changed.push(plant);
        match fixture.app(&root) {
            Err(Error::Refused(fault)) if fault.contains(says) => {}
            found => wrong.push(format!(
                "{name} must be refused as `{says}`; found {:?}",
                found.map(|files| files.len())
            )),
        }
    }
    none(&wrong)
}

#[test]
fn a_file_the_checkout_has_no_more_is_laid_out_of_git() -> Result<(), String> {
    let root = Path::new(support::CRATE).join("../..");
    let mut wrong = Vec::new();
    // Moved on: the checkout has another file there, and Git the one that is named.
    let (commit, [mode, sha256, blob]) = MOVED;
    let moved = Changed {
        path: "trial/Cargo.toml".to_owned(),
        mode: mode.to_owned(),
        sha256: sha256.to_owned(),
        blob: blob.to_owned(),
    };
    let mut fixture = named("trial-2")?;
    commit.clone_into(&mut fixture.commit);
    fixture.changed = vec![moved.clone()];
    let bytes = app(&fixture)?.remove(&moved.path).unwrap_or_default();
    if !String::from_utf8_lossy(&bytes).contains("version = \"=0.5.0\"") {
        wrong.push("a file the checkout has no more must come out of Git".to_owned());
    }
    let plants = [
        ("sha256", "has other bytes"),
        ("blob", "Git has no such object"),
        ("own", "is the commit's own"),
    ];
    for (what, says) in plants {
        let mut plant = moved.clone();
        match what {
            "sha256" => plant.sha256 = "0".repeat(64),
            "blob" => plant.blob = "0".repeat(40),
            _ => named("trial-1")?.commit.clone_into(&mut fixture.commit),
        }
        fixture.changed = vec![plant];
        if !matches!(fixture.app(&root), Err(Error::Refused(fault)) if fault.contains(says)) {
            wrong.push(format!("another {what} must be refused as `{says}`"));
        }
    }
    none(&wrong)
}

#[test]
fn a_file_laid_over_the_commit_is_read_through_no_link() -> Result<(), String> {
    let root = support::scratch("changed")?;
    let said = |error: std::io::Error| error.to_string();
    fs::create_dir_all(root.join("trial/src")).map_err(said)?;
    fs::write(root.join("trial/src/one.rs"), "one\n").map_err(said)?;
    symlink("one.rs", root.join("trial/src/link.rs")).map_err(said)?;
    symlink("src", root.join("trial/other")).map_err(said)?;
    let one = |path: &str| Changed {
        path: path.to_owned(),
        mode: "100644".to_owned(),
        sha256: "2c8b08da5ce60398e1f19af0e5dccc744df274b826abe585eaba68c525434806".to_owned(),
        blob: String::new(),
    };
    fs::write(root.join("trial/src/run.rs"), "one\n").map_err(said)?;
    let run = fs::Permissions::from_mode(0o700);
    fs::set_permissions(root.join("trial/src/run.rs"), run).map_err(said)?;
    let mut wrong = Vec::new();
    for (path, is_there) in [
        ("trial/src/one.rs", true),
        ("trial/src/run.rs", false),
        ("trial/src", false),
        ("trial/src/none.rs", false),
    ] {
        let found = one(path).here(&root).map_err(|error| error.to_string())?;
        if found.is_some() != is_there {
            wrong.push(format!("{path}: found {found:?}"));
        }
    }
    for path in ["trial/src/link.rs", "trial/other/one.rs"] {
        let found = one(path).here(&root);
        if !matches!(&found, Err(Error::Refused(fault)) if fault.contains("behind one")) {
            wrong.push(format!("{path} is a link, or behind one; found {found:?}"));
        }
    }
    none(&wrong)
}

#[test]
fn a_round_stands_on_the_eight_files_of_its_commit() -> Result<(), String> {
    let fixture = trial()?;
    let mut app = app(&fixture)?;
    let own = |app: &Files| fixture.helpers(app).map_err(|error| error.to_string());
    let helpers = own(&app)?;
    let there: Vec<&String> = app
        .keys()
        .filter_map(|path| Some((path, path.strip_prefix("trial/tests/product/")?)))
        .filter(|(_, name)| !name.contains('/'))
        .map(|(path, _)| path)
        .collect();
    if helpers.len() != 8 || there.len() != 8 {
        return Err(format!(
            "they must be the commit's eight, and it has {there:?}"
        ));
    }
    let mut wrong = Vec::new();
    let mut found = |what: &str, files: &Files, expected: Option<&str>| {
        let name = round::unlike(&helpers, files);
        if name != expected {
            wrong.push(format!("{what}: expected {expected:?}, found {name:?}"));
        }
    };
    found("the same", &helpers.clone(), None);
    let mut files = helpers.clone();
    files.entry("shared.ts".to_owned()).or_default().push(b' ');
    found("one changed", &files, Some("shared.ts"));
    files = helpers.clone();
    files.remove("guard.ts");
    found("one gone", &files, Some("guard.ts"));
    files = helpers.clone();
    files.insert("more.ts".to_owned(), Vec::new());
    found("one more", &files, Some("more.ts"));
    app.remove("trial/tests/product/app.ts");
    if own(&app).is_ok() {
        wrong.push("a commit without app.ts must be an error".to_owned());
    }
    none(&wrong)
}

/// A stored file of the planted state.
fn stored_file(disk: &str, path: &str) -> Stored {
    Stored {
        disk: disk.to_owned(),
        path: path.to_owned(),
        size: 12,
        sha256: "planted".to_owned(),
    }
}

/// The files of the planted state: two of one row and of one kind, and one of another.
fn files() -> Vec<Stored> {
    vec![
        stored_file("public", "probe/a.bin"),
        stored_file("local", "tasks/1/attachments/Zx81planted.pdf"),
        Stored {
            sha256: "another".to_owned(),
            ..stored_file("local", "tasks/1/attachments/Ab12planted.pdf")
        },
        stored_file("local", "announcements/7/picture/Pi3planted.png"),
    ]
}

/// The state of the planted `lines` and `files`.
fn state(lines: &str, files: Vec<Stored>) -> Result<Snapshot, String> {
    Snapshot::new(&trial()?, "planted", lines, files).map_err(|error| error.to_string())
}

#[test]
fn a_state_is_masked_as_the_fixture_says_and_no_more() -> Result<(), String> {
    let lines = planted("rows.jsonl")?;
    let first = state(&lines, files())?;
    let text = first.text().map_err(|error| error.to_string())?;
    let golden = Path::new(support::CRATE).join("golden/trial/state.json");
    support::held(&golden, &text)?;
    // The word that is a name's letters stays in the one column where it is a word.
    if text.matches("planted.").count() != 0 || text.matches("Zx81planted").count() != 1 {
        return Err("a generated name is in the state, or a word of a row is gone".to_owned());
    }
    let changes = [
        (
            "\"title\":\"Return the key\"",
            "\"title\":\"Return a key\"",
            "table tasks: row 1: title",
        ),
        ("\"last\":2", "\"last\":3", "sequence tasks_id_seq"),
        (
            "\"password\":\"plain\"",
            "\"password\":\"\"",
            "table users: row 2: password",
        ),
        (
            "\"id\":\"s2\"}}",
            "\"id\":\"s2\"}}\n{\"table\":\"sessions\",\"row\":{}}",
            "table sessions: its count",
        ),
    ];
    for (from, to, says) in changes {
        let found = first.differences(&state(&lines.replacen(from, to, 1), files())?);
        if found != [says] {
            return Err(format!(
                "{to} must be told as `{says}` alone; found {found:?}"
            ));
        }
    }
    let found = first.differences(&state(&lines, files().into_iter().skip(1).collect())?);
    if found != ["file public probe/a.bin"] {
        return Err(format!(
            "a file that is gone must be told alone; found {found:?}"
        ));
    }
    let without = lines.replacen("{\"table\":\"jobs\",\"column\":\"payload\"}\n", "", 1);
    match state(&without, files()) {
        Err(fault) if fault.contains("the mask jobs.payload finds no such") => Ok(()),
        found => Err(format!(
            "a mask of no column must be a fault; found {found:?}"
        )),
    }
}

#[test]
fn a_stored_file_is_told_by_its_place_and_never_by_its_name() -> Result<(), String> {
    let lines = planted("rows.jsonl")?;
    let first = state(&lines, files())?;
    // The random values may be any, and the state is the same.
    let other = lines
        .replace("Zx81planted.pdf", "Qq99.pdf")
        .replace("Ab12planted.pdf", "Aa11.pdf")
        .replace("\"random\"", "\"another\"");
    let renamed: Vec<Stored> = files()
        .into_iter()
        .map(|one| Stored {
            path: one
                .path
                .replace("Zx81planted", "Qq99")
                .replace("Ab12planted", "Aa11"),
            ..one
        })
        .rev()
        .collect();
    none(&first.differences(&state(&other, renamed)?))?;
    let first_of = "file local tasks/1/attachments/<generated 1>.pdf";
    let second = "file local tasks/1/attachments/<generated 2>.pdf";
    let unnamed = "file local tasks/1/attachments/<unnamed 1>.pdf";
    let row = "table tasks: row 1: attachments";
    let with = |change: &dyn Fn(&mut Vec<Stored>)| {
        let mut all = files();
        change(&mut all);
        all
    };
    let is_second = |one: &Stored| one.path.contains("Ab12planted");
    let twice = lines.replacen("Ab12planted.pdf", "Zx81planted.pdf", 1);
    let crossed = lines
        .replace("Zx81planted.pdf", "aside")
        .replace("Ab12planted.pdf", "Zx81planted.pdf")
        .replace("aside", "Ab12planted.pdf");
    let word = lines.replacen("Zx81planted is a word", "Zx82planted is a word", 1);
    let cases: [(&str, &str, Vec<Stored>, &[&str]); 7] = [
        (
            "the second file has other bytes",
            &lines,
            with(&|all| {
                for one in all.iter_mut().filter(|one| is_second(one)) {
                    one.sha256 = "changed".to_owned();
                }
            }),
            &[second],
        ),
        (
            "the second file is gone",
            &lines,
            with(&|all| all.retain(|one| !is_second(one))),
            &[second],
        ),
        (
            "a file no row names",
            &lines,
            with(&|all| all.push(stored_file("local", "tasks/1/attachments/Nn00.pdf"))),
            &[unnamed],
        ),
        (
            "a file of the first's bytes under another disk",
            &lines,
            with(&|all| all.push(stored_file("public", "tasks/1/attachments/Zx81planted.pdf"))),
            &["file public tasks/1/attachments/<generated 1>.pdf"],
        ),
        (
            "the row names the first twice",
            &twice,
            files(),
            &[row, second, unnamed],
        ),
        (
            "the row names them the other way",
            &crossed,
            files(),
            &[first_of, second],
        ),
        (
            "a word of a row that is a name's letters",
            &word,
            files(),
            &["table announcements: row 7: body"],
        ),
    ];
    for (name, lines, stored, says) in cases {
        let changed = state(lines, stored)?;
        let found = first.differences(&changed);
        if found != says {
            return Err(format!("{name}: expected {says:?}, found {found:?}"));
        }
        if changed.files.iter().any(|one| {
            let name = one.path.rsplit('/').next().unwrap_or_default();
            one.path.starts_with("tasks/") && !name.starts_with('<')
        }) {
            return Err(format!("{name}: a random name is in the state"));
        }
    }
    Ok(())
}

#[test]
fn a_mail_is_told_without_its_text() -> Result<(), String> {
    let fixture = trial()?;
    let found: Vec<String> = mail::read(&planted("mail.jsonl")?, &fixture.reminder)
        .iter()
        .map(ToString::to_string)
        .collect();
    let expected = [
        "mail to visitor-a@example.test: Thank you for your question; marks: a",
        "mail to trial@example.test: Tasks due; marks: a, b; day: 2026-10-24; \
         Return the key: 2; Water the plants: 1; others: 1",
        "mail to new@example.test: You are invited; marks: none",
        "mail to trial@example.test: Tasks due; marks: none; day: none; \
         Return the key: 0; Water the plants: 0; others: 1",
    ];
    if found == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, found {found:?}"))
    }
}

/// What the scan is planted with.
#[derive(Debug, Deserialize)]
struct Scanned {
    private: Vec<String>,
    caught: BTreeMap<String, (String, String)>,
    let_through: BTreeMap<String, String>,
}

#[test]
fn what_may_not_be_kept_is_found() -> Result<(), String> {
    let planted: Scanned = json("scan.json")?;
    let mut wrong = Vec::new();
    for (name, (text, kind)) in &planted.caught {
        let found = scan::found(text, &planted.private);
        if found != Some(kind.as_str()) {
            wrong.push(format!("{name}: expected `{kind}`, found {found:?}"));
        }
    }
    let start = ("start.json".to_owned(), trial()?.start_state().to_owned());
    for (name, text) in planted.let_through.into_iter().chain([start]) {
        if let Some(found) = scan::found(&text, &planted.private) {
            wrong.push(format!(
                "{name}: it may be kept, and was caught as `{found}`"
            ));
        }
    }
    none(&wrong)
}

#[test]
fn a_round_takes_the_four_probes_and_nothing_else() -> Result<(), String> {
    let mut wrong = Vec::new();
    for id in ["clocks", "clocks-node-left", "writes", "looks"] {
        if Probe::named(id).is_err() {
            wrong.push(format!("{id} is a probe"));
        }
    }
    let manifest = Path::new(support::CRATE).join("golden/rust-6722175.json");
    let manifest: Value = serde_json::from_str(&support::text(&manifest)?)
        .map_err(|error| format!("the manifest: {error}"))?;
    let mut keys = Vec::new();
    names(manifest.get("cases").unwrap_or(&Value::Null), &mut keys);
    if keys.len() < 74 {
        return Err(format!(
            "the manifest must name the 74 cases, and names {}",
            keys.len()
        ));
    }
    let more = [
        "",
        "keep-notes/write-a-note",
        "clocks.spec.ts",
        "./clocks",
        "../probes/clocks.spec.ts",
        "/tmp/clocks",
        "clocks looks",
        "clocks,looks",
        "Clocks",
    ];
    for id in keys.into_iter().chain(more.map(str::to_owned)) {
        if !matches!(Probe::named(&id), Err(Error::Refused(_))) {
            wrong.push(format!("`{id}` is no probe, and was taken"));
        }
    }
    let reports: Reports = json("reports.json")?;
    let is_right = |found: &Result<(), Error>, says: &Option<String>| match (found, says) {
        (Ok(()), None) => true,
        (Err(Error::Refused(fault)), Some(says)) => fault.contains(says),
        _ => false,
    };
    for (name, (title, says, report)) in reports.named {
        let found = Report::read(&report.to_string(), &title).map(|_| ());
        if !is_right(&found, &says) {
            wrong.push(format!("{name}: expected {says:?}, found {found:?}"));
        }
    }
    for (name, (says, report)) in reports.listed {
        let found = Report::listed(&report.to_string(), "looks");
        if !is_right(&found, &says) {
            wrong.push(format!("{name}: expected {says:?}, found {found:?}"));
        }
    }
    for (name, (says, report)) in reports.ran {
        let report = Report::read(&report.to_string(), "looks");
        let found = report.map_err(|error| error.to_string())?.faults();
        if found != says {
            wrong.push(format!("{name}: expected {says:?}, found {found:?}"));
        }
    }
    none(&wrong)
}

/// The planted reports of a runner: what one names, of a list, and of a run.
#[derive(Debug, Deserialize)]
struct Reports {
    named: BTreeMap<String, (String, Option<String>, Value)>,
    listed: BTreeMap<String, (Option<String>, Value)>,
    ran: BTreeMap<String, (Vec<String>, Value)>,
}

/// The planted readings of the probe `clocks`, and what is changed in each case.
#[derive(Debug, Deserialize)]
struct Readings {
    whole: Value,
    cases: Vec<(String, BTreeMap<String, Value>, Vec<String>)>,
}

/// One reading of the probe `clocks`.
#[derive(Debug, Deserialize)]
struct Reading {
    said: Value,
    distance: i64,
    round: (i64, i64),
    rows: Rows,
}

#[test]
fn each_time_of_a_round_is_held_to_the_host_s_around_it() -> Result<(), String> {
    let readings: Readings = json("clocks.json")?;
    let mut wrong = Vec::new();
    for (name, changes, says) in readings.cases {
        let mut changed = readings.whole.clone();
        for (at, value) in changes {
            let place = changed.pointer_mut(&at);
            *place.ok_or_else(|| format!("{name}: there is no {at}"))? = value;
        }
        let one: Reading =
            serde_json::from_value(changed).map_err(|error| format!("{name}: {error}"))?;
        let found = round::judged(&one.said.to_string(), one.distance, one.round, &one.rows);
        let found = found.map_err(|error| error.to_string())?;
        if found != says {
            wrong.push(format!("{name}: expected {says:?}, found {found:?}"));
        }
    }
    none(&wrong)
}

#[test]
fn a_child_of_no_allowed_program_is_watched_and_never_signaled() -> Result<(), String> {
    let failed = |error: std::io::Error| error.to_string();
    // The shell waits for its own `sleep`, and both end by themselves.
    let mut shell = Command::new("/bin/sh")
        .args(["-c", "/usr/bin/sleep 3 & wait"])
        .current_dir("/")
        .spawn()
        .map_err(failed)?;
    let program = Path::new("/bin/sh").canonicalize().map_err(failed)?;
    let own = process::look(shell.id(), "0-pin.out").ok_or("the shell is not there")?;
    let allowed = |one: &Process| Ok::<bool, String>(Path::new(&one.program) == program);
    let end = Instant::now() + Duration::from_secs(2);
    let (mut known, mut watched) = (Vec::new(), Vec::new());
    // The child is a copy of the shell until it becomes `sleep`.
    while Instant::now() < end && watched.is_empty() {
        (known, watched) = process::sorted(std::slice::from_ref(&own), allowed)?;
        thread::sleep(Duration::from_millis(10));
    }
    let [child] = watched.as_slice() else {
        return Err(format!("the shell's child must be watched: {watched:?}"));
    };
    if known != [own] || !child.program.ends_with("sleep") && !child.program.contains("coreutils") {
        return Err(format!("the shell alone is known: {known:?} and {child:?}"));
    }
    for one in &known {
        process::send(one, Signal::Term).map_err(|error| error.to_string())?;
    }
    shell.wait().map_err(failed)?;
    if process::is_there(child) {
        Ok(())
    } else {
        Err("the child must be there after the known ones were asked to end".to_owned())
    }
}

#[test]
fn what_a_program_did_not_take_is_an_error_though_it_ended_well() -> Result<(), String> {
    let much = vec![b'x'; 1 << 20];
    let given = |program: &str| process::output(&mut Command::new(program), Some(&much));
    if given("/usr/bin/true").is_ok() {
        return Err("`true` takes nothing, and that must be told".to_owned());
    }
    let failed = given("/usr/bin/false").map_err(|error| error.to_string())?;
    let whole = given("/usr/bin/cat").map_err(|error| error.to_string())?;
    if failed.status.success() || whole.stdout != much {
        return Err("a program that failed says so itself, and one that read all is whole".into());
    }
    Ok(())
}

/// Every text under a `name` of `value`.
fn names(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(all) => {
            for (name, one) in all {
                match one {
                    Value::String(text) if name == "name" => found.push(text.clone()),
                    _ => names(one, found),
                }
            }
        }
        Value::Array(all) => {
            for one in all {
                names(one, found);
            }
        }
        _ => {}
    }
}

/// Fails when `wrong` holds anything, and says all of it.
fn none(wrong: &[String]) -> Result<(), String> {
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("{} are wrong:\n{}", wrong.len(), wrong.join("\n")))
    }
}
