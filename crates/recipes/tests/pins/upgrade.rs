//! A run in an app that a newer `ignibyte` gave a migration: `wf start` and
//! `plan` take what `ignibyte regenerate` writes on the last commit, whenever
//! it was written, and nothing else that lies among the migrations. Each
//! planted case is one change of an app that was taken without it. Every
//! version is written here, days before the replay's, so no pin waits for the
//! clock or is decided by it.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::product;
use crate::support;
use crate::wall;
use crate::workflow;
use crate::workflow::NAME;

/// The app's migrations.
const FOLDER: &str = "database/migrations";

/// The migration an older inbox lacks, after its version.
const BODY: &str = "_add_body_to_inbox_items_table.rs";

/// The migration a less old inbox lacks, after its version.
const KEY: &str = "_add_key_to_inbox_items_table.rs";

/// The migration an older schedule lacks, after its version.
const QUEUED: &str = "_add_queued_id_to_job_runs_table.rs";

/// The alter of a spec the base has ahead of its snapshot.
const ALTER: &str = "_alter_incidents_table.rs";

/// The newest migration of every base here.
const NEWEST: &str = "2026_12_21_100102";

/// The versions the replay's migrations are given, in their order.
const DATES: [&str; 3] = [
    "2026_12_21_110000",
    "2026_12_21_110001",
    "2026_12_21_110002",
];

/// A migration of every base, which the app has run.
const OLD: &str = "database/migrations/2026_12_18_100000_create_vehicles_table.rs";

/// The spec whose change the base holds, in the cases with an alter.
const INCIDENT: &str = "entities/incident.entity.toml";

/// A change made to an app.
type Change = fn(&Path) -> Result<(), String>;

/// The path of the app's migration `name` at `version`.
fn at(version: &str, name: &str) -> String {
    format!("{FOLDER}/{version}{name}")
}

/// The one migration of `app` in `folder` whose name after its version is
/// `name`, by its path.
fn found(app: &Path, folder: &str, name: &str) -> Result<String, String> {
    let entries = fs::read_dir(app.join(folder)).map_err(|error| error.to_string())?;
    for entry in entries {
        let file = entry
            .map_err(|error| error.to_string())?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if file.ends_with(name) {
            return Ok(format!("{folder}/{file}"));
        }
    }
    Err(format!("{folder} has no migration *{name}"))
}

/// Moves the file `from` of `app` to `to`.
fn rename(app: &Path, from: &str, to: &str) -> Result<(), String> {
    fs::rename(app.join(from), app.join(to)).map_err(|error| format!("{from}: {error}"))
}

/// Deletes the file `path` of `app`.
fn delete(app: &Path, path: &str) -> Result<(), String> {
    fs::remove_file(app.join(path)).map_err(|error| format!("{path}: {error}"))
}

/// Adds a line to the file `path` of `app`.
fn lengthen(app: &Path, path: &str) -> Result<(), String> {
    let text = wall::text(app, path)?;
    wall::put(app, path, &format!("{text}// more\n"))
}

/// Commits `app` as the older app a run begins from.
fn commit(app: &Path) -> Result<(), String> {
    workflow::git(app, &["init", "--quiet", "--initial-branch", "main"])?;
    workflow::git(app, &["add", "--all"])?;
    workflow::git(app, &["commit", "--quiet", "--message", "as it was"])
}

/// An app named `name`, with an inbox and a job on a schedule and without the
/// migrations `lacking`, as an older `ignibyte` left it; `change` is made
/// before it is committed.
fn older(name: &str, lacking: &[&str], change: Change) -> Result<PathBuf, String> {
    let app = support::scratch(name, &support::folder("recipes/notification/inbox"))?;
    for name in lacking {
        delete(&app, &found(&app, FOLDER, name)?)?;
    }
    for command in product::MODEL {
        support::done(&app, command)?;
    }
    change(&app)?;
    commit(&app)?;
    Ok(app)
}

/// No change.
const NOTHING: Change = |_| Ok(());

/// Puts a field into the spec of an incident, ahead of its snapshot.
const AHEAD: Change = |app| {
    support::edit(
        app,
        INCIDENT,
        "[fields]\n",
        "[fields]\nrank = { type = \"int\", default = 0 }\n",
    )
};

/// Runs `ignibyte regenerate` in `app` and dates the migrations `names` it
/// wrote, in their order, with `dates`.
fn regenerate(app: &Path, names: &[&str], dates: &[&str]) -> Result<(), String> {
    support::done(app, &["regenerate"])?;
    for (name, date) in names.iter().zip(dates) {
        rename(app, &found(app, FOLDER, name)?, &at(date, name))?;
    }
    support::done(app, &["regenerate", "--check"]).map(|_| ())
}

/// A copy of `app` named `name`, its repository with it.
fn copy(app: &Path, name: &str) -> Result<PathBuf, String> {
    support::scratch(name, app)
}

/// Begins the run in `app` and writes its spec.
fn begin(app: &Path) -> Result<(), String> {
    support::done(app, &["wf", "start", NAME])?;
    workflow::spec(app)
}

/// Holds `plan` in `app` to passing.
fn passes(app: &Path) -> Result<(), String> {
    support::done(app, &["wf", "pass"])?;
    workflow::says(app, "at `code`")
}

/// Holds `ignibyte <arguments>` in `app` to exit 1 for `wanted` and nothing
/// else, a line each.
fn names(app: &Path, arguments: &[&str], wanted: &[String]) -> Result<(), String> {
    let run = support::run(app, arguments)?;
    let mut told: Vec<&str> = run
        .stderr
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .collect();
    told.sort_unstable();
    let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    if run.code == Some(1) && told == wanted {
        Ok(())
    } else {
        Err(format!(
            "`ignibyte {}` must exit 1 and name {wanted:?} alone; it exited {:?}: {}{}",
            arguments.join(" "),
            run.code,
            run.stdout,
            run.stderr
        ))
    }
}

/// Holds `wf start` and `plan` to refusing the files `at_fault`, and them
/// alone, once `change` is made to `ready`, an app they take without it, and to
/// `begun`, the same with its run begun.
fn refused(
    (ready, begun): (&Path, &Path),
    name: &str,
    change: Change,
    at_fault: &[String],
) -> Result<(), String> {
    let app = copy(ready, &format!("{name}-start"))?;
    change(&app)?;
    names(&app, &["wf", "start", NAME], at_fault).map_err(|error| format!("{name}: {error}"))?;
    let app = copy(begun, &format!("{name}-plan"))?;
    change(&app)?;
    let reasons: Vec<String> = at_fault
        .iter()
        .map(|path| format!("{path} is changed, and the plan has not passed"))
        .collect();
    names(&app, &["wf", "pass"], &reasons).map_err(|error| format!("{name}: {error}"))
}

/// The valid control of the planted cases: an older app with the inbox's and
/// the job's migrations regenerated, which starts a run; and that app with the
/// run begun, whose copy passes `plan`.
fn control(name: &str) -> Result<(PathBuf, PathBuf), String> {
    let ready = older(&format!("{name}-ready"), &[BODY, QUEUED], NOTHING)?;
    regenerate(&ready, &[BODY, QUEUED], &DATES)?;
    let begun = copy(&ready, &format!("{name}-begun"))?;
    begin(&begun)?;
    passes(&copy(&begun, &format!("{name}-control"))?)?;
    Ok((ready, begun))
}

#[test]
fn a_run_starts_beside_regenerated_migrations_and_its_plan_passes() -> Result<(), String> {
    let cases: [(&str, &[&str], Change); 6] = [
        ("upgrade-one", &[BODY], NOTHING),
        ("upgrade-key", &[KEY], NOTHING),
        ("upgrade-job", &[QUEUED], NOTHING),
        ("upgrade-inbox", &[BODY, KEY, QUEUED], NOTHING),
        ("upgrade-pair", &[BODY, QUEUED], NOTHING),
        ("upgrade-alter", &[ALTER, BODY, QUEUED], AHEAD),
    ];
    for (name, wanted, change) in cases {
        let lacking: Vec<&str> = wanted.iter().copied().filter(|one| *one != ALTER).collect();
        let base = older(name, &lacking, change)?;
        let before = copy(&base, &format!("{name}-before"))?;
        regenerate(&before, wanted, &DATES)?;
        begin(&before).map_err(|error| format!("{name}, before: {error}"))?;
        passes(&before).map_err(|error| format!("{name}, before: {error}"))?;

        begin(&base)?;
        regenerate(&base, wanted, &DATES)?;
        passes(&base).map_err(|error| format!("{name}, after: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_regenerated_migration_may_have_any_later_version() -> Result<(), String> {
    let base = older("upgrade-dated", &[BODY, QUEUED], NOTHING)?;
    let cases = [
        ("minute", ["2026_12_21_100103", "2026_12_21_100203"]),
        ("day", ["2026_12_21_110000", "2026_12_22_110000"]),
        ("far", ["2026_12_21_110000", "2099_01_01_000000"]),
        ("later", ["2099_01_01_000000", "2099_01_01_000001"]),
    ];
    for (name, dates) in cases {
        let app = copy(&base, &format!("upgrade-dated-{name}"))?;
        regenerate(&app, &[BODY, QUEUED], &dates)?;
        begin(&app).map_err(|error| format!("{name}: {error}"))?;
        passes(&app).map_err(|error| format!("{name}: {error}"))?;
    }
    // As the command itself dates them: the first as it is told, the next by the clock.
    let app = copy(&base, "upgrade-dated-at")?;
    support::done(&app, &["regenerate", "--at", "2026_12_21_110000"])?;
    begin(&app)?;
    passes(&app)
}

#[test]
fn a_regenerated_migration_of_a_module_is_taken_in_the_module() -> Result<(), String> {
    const HOME: &str = "modules/library/database/migrations";
    const NAME_OF_IT: &str = "_alter_books_table.rs";
    let ready = support::scratch("upgrade-module", &support::folder("recipes/module/golden"))?;
    for command in product::MODEL {
        support::done(&ready, command)?;
    }
    support::edit(
        &ready,
        "modules/library/entities/book.entity.toml",
        "[fields]\n",
        "[fields]\npages = { type = \"int\", default = 0 }\n",
    )?;
    commit(&ready)?;
    support::done(&ready, &["regenerate", "--at", "2026_12_14_150000"])?;
    let begun = copy(&ready, "upgrade-module-begun")?;
    begin(&begun)?;
    passes(&copy(&begun, "upgrade-module-control")?)?;

    let own = format!("{HOME}/2026_12_14_150000{NAME_OF_IT}");
    let moved = format!("{FOLDER}/2026_12_14_150000{NAME_OF_IT}");
    let app = copy(&ready, "upgrade-module-moved-start")?;
    rename(&app, &own, &moved)?;
    names(&app, &["wf", "start", NAME], std::slice::from_ref(&moved))?;
    rename(&begun, &own, &moved)?;
    names(
        &begun,
        &["wf", "pass"],
        &[
            format!("{moved} is changed, and the plan has not passed"),
            lacks(&format!("{HOME}/…{NAME_OF_IT}")),
        ],
    )?;
    // Later than the newest of the module, which is the newest of the app.
    let app = copy(&ready, "upgrade-module-early")?;
    let early = format!("{HOME}/2026_12_14_130000{NAME_OF_IT}");
    rename(&app, &own, &early)?;
    names(&app, &["wf", "start", NAME], &[early])
}

/// What `plan` says of the migration `path` the app has not.
fn lacks(path: &str) -> String {
    format!("{path} is missing: `ignibyte regenerate` writes that migration on the run's base")
}

#[test]
fn a_migration_that_is_not_the_recipes_is_refused() -> Result<(), String> {
    let [first, second, third] = DATES;
    let (ready, begun) = control("upgrade-planted")?;
    let cases: [(&str, Change, Vec<String>); 9] = [
        (
            "edited",
            |app| lengthen(app, &at(DATES[0], BODY)),
            vec![at(first, BODY)],
        ),
        (
            "unrelated",
            |app| {
                let text = wall::text(app, &at(DATES[0], BODY))?;
                wall::put(app, &at(DATES[2], "_add_color_to_vehicles_table.rs"), &text)
            },
            vec![at(third, "_add_color_to_vehicles_table.rs")],
        ),
        (
            "twice",
            |app| {
                let text = wall::text(app, &at(DATES[1], QUEUED))?;
                wall::put(app, &at(DATES[2], QUEUED), &text)
            },
            vec![at(second, QUEUED), at(third, QUEUED)],
        ),
        (
            "swapped",
            |app| rename(app, &at(DATES[0], BODY), &at(DATES[2], BODY)),
            vec![at(third, BODY), at(second, QUEUED)],
        ),
        (
            "together",
            |app| rename(app, &at(DATES[1], QUEUED), &at(DATES[0], QUEUED)),
            vec![at(first, BODY), at(first, QUEUED)],
        ),
        (
            "not-later",
            |app| rename(app, &at(DATES[0], BODY), &at(NEWEST, BODY)),
            vec![at(NEWEST, BODY)],
        ),
        (
            "earlier",
            |app| rename(app, &at(DATES[0], BODY), &at("2026_12_18_110000", BODY)),
            vec![at("2026_12_18_110000", BODY)],
        ),
        (
            "no-date",
            |app| rename(app, &at(DATES[1], QUEUED), &at("2026_13_01_000000", QUEUED)),
            vec![at("2026_13_01_000000", QUEUED)],
        ),
        (
            "beside-an-edit",
            |app| {
                lengthen(app, &at(DATES[0], BODY))?;
                lengthen(app, "src/inbox/mod.rs")
            },
            vec![at(first, BODY), "src/inbox/mod.rs".to_owned()],
        ),
    ];
    for (name, change, at_fault) in cases {
        // A generated file edited by hand is told by `regenerate --check` too.
        if name == "beside-an-edit" {
            let app = copy(&ready, "upgrade-beside-an-edit")?;
            change(&app)?;
            names(&app, &["wf", "start", NAME], &at_fault)?;
            continue;
        }
        refused(
            (&ready, &begun),
            &format!("upgrade-{name}"),
            change,
            &at_fault,
        )?;
    }
    Ok(())
}

#[test]
fn a_migration_that_was_there_is_not_changed() -> Result<(), String> {
    const LATER: &str = "database/migrations/2026_12_21_120000_create_vehicles_table.rs";
    let (ready, begun) = control("upgrade-old")?;
    let cases: [(&str, Change, Vec<String>); 3] = [
        ("edited", |app| lengthen(app, OLD), vec![OLD.to_owned()]),
        ("deleted", |app| delete(app, OLD), vec![OLD.to_owned()]),
        (
            "dated-anew",
            |app| rename(app, OLD, LATER),
            vec![OLD.to_owned(), LATER.to_owned()],
        ),
    ];
    for (name, change, at_fault) in cases {
        refused(
            (&ready, &begun),
            &format!("upgrade-old-{name}"),
            change,
            &at_fault,
        )?;
    }
    Ok(())
}

#[test]
fn a_plan_names_a_migration_that_is_missing() -> Result<(), String> {
    // The snapshot has moved with the alter, so the check of the files is green.
    let app = older("upgrade-no-alter", &[], AHEAD)?;
    regenerate(&app, &[ALTER], &DATES)?;
    delete(&app, &at("2026_12_21_110000", ALTER))?;
    support::done(&app, &["regenerate", "--check"])?;
    begin(&app)?;
    names(
        &app,
        &["wf", "pass"],
        &[lacks(&format!("{FOLDER}/…{ALTER}"))],
    )?;

    // The rest of what `regenerate` wrote is no change of the run's.
    let app = older("upgrade-half", &[BODY, QUEUED], NOTHING)?;
    regenerate(&app, &[BODY, QUEUED], &DATES)?;
    begin(&app)?;
    delete(&app, &at("2026_12_21_110001", QUEUED))?;
    workflow::held(
        &app,
        &["wf", "pass"],
        &lacks(&format!("{FOLDER}/…{QUEUED}")),
    )?;
    support::done(&app, &["regenerate"])?;
    passes(&app)
}

#[test]
fn migrations_take_nothing_else_with_them() -> Result<(), String> {
    const HOOK: &str = ".claude/settings.json";
    const EARLY: &str = "src/services/early.rs";
    let app = older("upgrade-beside", &[BODY, QUEUED], |app| {
        support::done(app, &["make:workflow"])?;
        let text = wall::text(app, HOOK)?;
        wall::put(app, HOOK, &format!("{text}\n"))
    })?;
    regenerate(&app, &[BODY, QUEUED], &DATES)?;
    begin(&app)?;
    let ruler = format!(
        "{HOOK} measures the change, and this `ignibyte` writes it anew; name it in the spec's \
         `rulers`"
    );
    names(&app, &["wf", "pass"], &[ruler])?;
    support::edit(
        &app,
        &format!("specs/{NAME}.spec.toml"),
        "rulers = []",
        &format!("rulers = [\"{HOOK}\"]"),
    )?;
    support::done(&app, &["regenerate"])?;
    wall::put(&app, EARLY, "")?;
    names(
        &app,
        &["wf", "pass"],
        &[format!("{EARLY} is changed, and the plan has not passed")],
    )?;
    delete(&app, EARLY)?;
    passes(&app)
}

#[test]
fn a_regeneration_alone_asks_for_no_source_and_excuses_nothing_else() -> Result<(), String> {
    let make = [
        "make:spec",
        NAME,
        "--intent",
        "The app is written by a newer `ignibyte`.",
        "--capability",
        "finish-task",
        "--answer=see=as it is",
        "--answer=change=as it is",
        "--answer=private=as it is",
        "--answer=delete=as it is",
        "--answer=told=as it is",
        "--answer=kept=as it is",
        "--answer=amount=as it is",
    ];
    let app = older("upgrade-alone", &[BODY, QUEUED], NOTHING)?;
    // With nothing written anew there is no regeneration to speak of.
    support::done(&app, &["wf", "start", NAME])?;
    workflow::held(&app, &make, "ignibyte wf read")?;
    regenerate(&app, &[BODY, QUEUED], &DATES)?;
    // A regeneration that something else came with is no longer one, before a draft too.
    let mixed: [(&str, Change); 2] = [
        ("upgrade-alone-model", |app| {
            support::edit(app, "product/product.toml", "One person", "A person")
        }),
        ("upgrade-alone-scenario", |app| {
            lengthen(app, "tests/product/shared.ts")
        }),
    ];
    for (name, change) in mixed {
        let app = copy(&app, name)?;
        change(&app)?;
        workflow::held(&app, &make, "ignibyte wf read")?;
        let spec = format!("specs/{NAME}.spec.toml");
        if app.join(&spec).exists() {
            return Err(format!("{name}: {spec} may not be written"));
        }
    }
    support::done(&app, &make)?;
    let edited = copy(&app, "upgrade-alone-edited")?;
    passes(&app)?;
    workflow::says(&app, "no source required: a regeneration alone")?;
    // A file it did not write ends that, once there is code.
    lengthen(&app, "src/lib.rs")?;
    workflow::says(&app, "`ignibyte wf reopen plan --because <why>`")?;
    // So does a change of the model, at the plan.
    support::edit(&edited, "product/product.toml", "One person", "A person")?;
    workflow::held(&edited, &["wf", "pass"], "unread capability:finish-task")
}
