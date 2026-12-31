//! The `crud` recipe: its golden, its refusals, what `regenerate` rewrites
//! when a spec gains a field, and what `regenerate --check` names.

use std::path::PathBuf;

use crate::golden;
use crate::support;

/// `make:entity` for `Task`, which has a field of each type a crud's form
/// takes.
const TASK: &[&str] = &[
    "make:entity",
    "Task",
    "--field",
    "title:string:120",
    "--field",
    "details:text:optional",
    "--field",
    "priority:int=0",
    "--field",
    "estimate:bigint:optional",
    "--field",
    "budget:decimal:8,2:optional",
    "--field",
    "done:bool=false",
    "--field",
    "due:date:optional",
    "--field",
    "status:enum:todo,doing,done=todo",
    "--field",
    "owner:reference:User",
    "--owner",
    "owner",
    "--about",
    "A task a user tracks.",
    "--at",
    "2026_12_14_130000",
];

/// The rows of `Task` that are kept as they are, as its spec says.
const GUARDS: &str = r#"
[[guard]]
on = ["delete"]
field = "status"
is = ["done"]
says = "A task that is done is kept, for the record."

[[guard]]
on = ["edit"]
field = "status"
is = ["done"]
says = "A task that is done is not changed."
"#;

/// The spec of `Task`.
const SPEC: &str = "entities/task.entity.toml";

/// Adds `text` to the end of the spec of `Task` in `app`.
fn say(app: &std::path::Path, text: &str) -> Result<(), String> {
    let path = app.join(SPEC);
    let spec = std::fs::read_to_string(&path).map_err(|error| format!("{SPEC}: {error}"))?;
    std::fs::write(&path, spec + text).map_err(|error| format!("{SPEC}: {error}"))
}

/// The files of the `Note` crud that are the app's.
const SEAMS: [&str; 5] = [
    "src/http/handlers/notes.rs",
    "pages/notes/index.page.toml",
    "pages/notes/show.page.toml",
    "pages/notes/create.page.toml",
    "pages/notes/edit.page.toml",
];

/// The golden: the seed with the shell, three entities, and the cruds of
/// the two that have an owner.
fn golden() -> PathBuf {
    support::folder("recipes/crud/golden")
}

/// Holds each of `paths` in `app` to what it is in the golden.
fn unchanged(app: &std::path::Path, paths: &[&str]) -> Result<(), String> {
    let (wanted, found) = (support::tree(&golden())?, support::tree(app)?);
    for path in paths {
        if wanted.get(*path) != found.get(*path) {
            return Err(format!("{path} is not as `make:crud` wrote it"));
        }
    }
    Ok(())
}

#[test]
fn the_crud_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("crud-golden", &support::seed())?;
    support::done(&app, &["make:shell"])?;
    support::done(&app, golden::NOTE)?;
    support::done(&app, golden::SAMPLE)?;
    support::done(&app, TASK)?;
    say(&app, GUARDS)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["make:crud", "Note"])?;
    support::done(&app, &["make:crud", "Task"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_guard_names_a_value_the_entity_has() -> Result<(), String> {
    let app = support::scratch("crud-guard", &golden())?;
    let first = "on = [\"delete\"]\nfield = \"status\"\nis = [\"done\"]\nsays = \"A task that is done is kept, for the record.\"";
    for (from, to, wanted) in [
        (
            "field = \"status\"",
            "field = \"title\"",
            "a guard is by `title`, which is no required `enum` of the entity",
        ),
        (
            "[\"done\"]",
            "[\"sold\"]",
            "a guard is by `status = sold`, which is none of its `values`",
        ),
        (
            "[\"done\"]",
            "[]",
            "the guard by `status` has no value in `is`",
        ),
        (
            "[\"delete\"]",
            "[]",
            "the guard by `status` is `on` nothing",
        ),
        (
            "\"A task that is done is kept, for the record.\"",
            "\" \"",
            "does not say why in `says`",
        ),
    ] {
        let changed = first.replace(from, to);
        support::edit(&app, SPEC, first, &changed)?;
        support::refused(&app, &["regenerate"], &[wanted])?;
        support::edit(&app, SPEC, &changed, first)?;
    }
    Ok(())
}

#[test]
fn make_crud_refuses_an_app_without_the_shell() -> Result<(), String> {
    let app = support::scratch("crud-no-shell", &golden::golden())?;
    support::refused(
        &app,
        &["make:crud", "Note"],
        &["the app has no shell", "ignibyte make:shell"],
    )
}

#[test]
fn make_crud_refuses_an_entity_the_app_does_not_have() -> Result<(), String> {
    let app = support::scratch("crud-no-entity", &golden())?;
    support::refused(
        &app,
        &["make:crud", "Invoice"],
        &["the app has no entity `Invoice`", "ignibyte make:entity"],
    )
}

#[test]
fn make_crud_refuses_an_entity_with_no_owner_and_names_each_field_it_cannot_take()
-> Result<(), String> {
    let app = support::scratch("crud-sample", &golden())?;
    support::refused(
        &app,
        &["make:crud", "Sample"],
        &[
            "entities/sample.entity.toml: it has no `owner`",
            "field `data` is a `json`",
        ],
    )
}

#[test]
fn make_crud_refuses_a_reference_whose_choices_have_no_name() -> Result<(), String> {
    let app = support::scratch("crud-choices", &golden())?;
    let owner = ["--field", "owner:reference:User", "--owner", "owner"];
    let entity = |arguments: &[&str]| {
        let mut all = vec!["make:entity"];
        all.extend(arguments);
        support::done(&app, &all)
    };
    entity(&[
        "Day",
        "--field",
        "on:date",
        "--field",
        "note:string:optional",
    ])?;
    let mut meeting = vec![
        "Meeting",
        "--field",
        "day:reference:Day",
        "--field",
        "guest:reference:User",
    ];
    meeting.extend(owner);
    entity(&meeting)?;
    support::refused(
        &app,
        &["make:crud", "Meeting"],
        &[
            "field `day` is a `reference`, which a crud cannot take",
            // A user is a member of the staff, which an app with no role has none of.
            "field `guest` refers to a member of the staff, a user with a role, and the app has no role",
        ],
    )
}

#[test]
fn make_crud_refuses_a_second_run() -> Result<(), String> {
    let app = support::scratch("crud-twice", &golden())?;
    support::refused(
        &app,
        &["make:crud", "Note"],
        &["`src/crud/note.rs` exists", "ignibyte regenerate"],
    )
}

#[test]
fn the_dry_run_of_make_crud_writes_nothing() -> Result<(), String> {
    let app = support::scratch("crud-dry-run", &support::seed())?;
    support::done(&app, &["make:shell"])?;
    support::done(&app, golden::NOTE)?;
    let before = support::tree(&app)?;
    let run = support::done(&app, &["make:crud", "Note", "--dry-run"])?;
    for want in [
        "would write src/crud/note.rs",
        "would write pages/notes/index.page.toml (seam)",
        "would write resources/views/pages/notes/index.html\n",
        "would wire src/lib.rs",
    ] {
        if !run.stdout.contains(want) {
            return Err(format!("the dry run does not say `{want}`: {}", run.stdout));
        }
    }
    let written = support::differences(&before, &support::tree(&app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}

#[test]
fn a_field_added_to_the_spec_reaches_the_generated_half_and_no_seam() -> Result<(), String> {
    let app = support::scratch("crud-field", &golden())?;
    support::edit(
        &app,
        "entities/note.entity.toml",
        "body = { type = \"text\" }\n",
        "body = { type = \"text\" }\npinned = { type = \"bool\", default = false }\n",
    )?;
    support::done(&app, &["regenerate", "--at", "2026_12_14_140000"])?;
    let found = support::tree(&app)?;
    for (path, want) in [
        ("src/crud/note.rs", "pub pinned: bool,"),
        ("src/crud/note.rs", "Field::new(\"pinned\", \"Pinned\""),
    ] {
        let text = found
            .get(path)
            .map(|bytes| String::from_utf8_lossy(bytes))
            .unwrap_or_default();
        if !text.contains(want) {
            return Err(format!("{path} does not hold `{want}` after `regenerate`"));
        }
    }
    unchanged(&app, &SEAMS)?;
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn check_names_an_edited_generated_crud_file() -> Result<(), String> {
    let app = support::scratch("crud-check", &golden())?;
    // Planted: the generated queries, the field list and the routes each
    // edited by hand.
    support::edit(
        &app,
        "src/crud/note.rs",
        "PER_PAGE: u64 = 20",
        "PER_PAGE: u64 = 50",
    )?;
    support::edit(
        &app,
        "resources/views/pages/tasks/index.html",
        "{% block main %}",
        "{% block main %}<!-- by hand -->",
    )?;
    support::edit(
        &app,
        "src/crud/mod.rs",
        "route.delete(\"/notes/{id}\", handlers::notes::destroy);\n",
        "",
    )?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &[
            "stale src/crud/note.rs (recipe `crud`)",
            "stale resources/views/pages/tasks/index.html (recipe `crud`)",
            "stale src/crud/mod.rs (recipe `crud`)",
        ],
    )
}

#[test]
fn a_seam_the_app_edited_is_left_as_it_is() -> Result<(), String> {
    let app = support::scratch("crud-seam", &golden())?;
    support::edit(
        &app,
        "pages/notes/index.page.toml",
        "title = \"Notes\"",
        "title = \"My notes\"",
    )?;
    support::edit(
        &app,
        "src/http/handlers/notes.rs",
        "Redirect::to(\"/notes\")",
        "Redirect::to(\"/account\")",
    )?;
    let edited = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    let written = support::differences(&edited, &support::tree(&app)?);
    // The page is the spec's, so it follows; the two seams stay as edited.
    let page = "resources/views/pages/notes/index.html";
    let text = std::fs::read_to_string(app.join(page)).map_err(|error| error.to_string())?;
    if written.len() == 1
        && written.iter().all(|line| line.contains(page))
        && text.contains("My notes")
    {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}

#[test]
fn regenerate_refuses_a_field_its_crud_cannot_take() -> Result<(), String> {
    let app = support::scratch("crud-json", &golden())?;
    support::edit(
        &app,
        "entities/note.entity.toml",
        "body = { type = \"text\" }\n",
        "body = { type = \"text\" }\nextra = { type = \"json\", optional = true }\n",
    )?;
    support::refused(
        &app,
        &["regenerate", "--at", "2026_12_14_140000"],
        &["entities/note.entity.toml: field `extra` is a `json`, which a crud cannot take"],
    )
}

/// The migrations in `folder` of `app` that make a table of sent forms.
fn sent(app: &std::path::Path, folder: &str) -> Result<Vec<String>, String> {
    let entries =
        std::fs::read_dir(app.join(folder)).map_err(|error| format!("{folder}: {error}"))?;
    let mut out = Vec::new();
    for entry in entries {
        let name = entry.map_err(|error| error.to_string())?.file_name();
        let name = name.to_string_lossy().into_owned();
        if name.ends_with("crud_sends_table.rs") {
            out.push(format!("{folder}/{name}"));
        }
    }
    Ok(out)
}

#[test]
fn an_app_from_before_is_given_the_table_of_its_sent_forms_once() -> Result<(), String> {
    // An app and a module of it, each with cruds of its own and each without its table.
    let app = support::scratch("crud-sent", &support::folder("recipes/module/golden"))?;
    let folder = "modules/library/database/migrations";
    let mut planted = sent(&app, folder)?;
    if planted.len() != 1 {
        return Err(format!("the module's golden has {planted:?}, not one"));
    }
    planted.push("modules/library/src/crud/sent.rs".to_owned());
    for path in &planted {
        std::fs::remove_file(app.join(path)).map_err(|error| format!("{path}: {error}"))?;
    }
    // A handler its owner edited calls what it did, and stays as it is.
    let handler = "modules/library/src/http/handlers/books.rs";
    support::edit(&app, handler, "\"Added.\"", "\"It is on the shelf.\"")?;
    let edited = std::fs::read(app.join(handler)).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &["missing the migration of `library_crud_sends` (recipe `crud`)"],
    )?;
    support::done(&app, &["regenerate", "--at", "2030_01_01_000000"])?;
    let wanted = vec![format!(
        "{folder}/2030_01_01_000000_create_library_crud_sends_table.rs"
    )];
    if sent(&app, folder)? != wanted {
        return Err(format!("the module has {:?}", sent(&app, folder)?));
    }
    let once = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    let changed = support::differences(&once, &support::tree(&app)?);
    let kept = std::fs::read(app.join(handler)).map_err(|error| error.to_string())?;
    if changed.is_empty() && kept == edited {
        Ok(())
    } else {
        Err(format!("a second run changed {changed:?}, or the handler"))
    }
}

#[test]
fn a_table_of_the_apps_named_as_the_sent_forms_are_is_refused() -> Result<(), String> {
    let app = support::scratch("crud-sent-taken", &support::folder("recipes/module/golden"))?;
    // No entity may take the name, the app's or a module's.
    for table in ["crud_sends", "library_crud_sends"] {
        let make = [
            "make:entity",
            "Letter",
            "--field",
            "title:string",
            "--table",
            table,
        ];
        support::refused(&app, &make, &["a name that the `crud` recipe keeps"])?;
    }
    // One an older app has already, with the very name of the recipe's migration.
    let folder = "modules/library/database/migrations";
    for path in sent(&app, folder)? {
        std::fs::remove_file(app.join(path)).map_err(|error| error.to_string())?;
    }
    let theirs = format!("{folder}/2026_01_01_000000_create_library_crud_sends_table.rs");
    let ours = "library_crud_sends";
    // It creates the table, gives another that name, or says too little to tell.
    for body in [
        format!("tx.schema()\n    .create(\n        \"{ours}\", |table| {{}})"),
        format!("tx.schema().rename(\"letters\", \"{ours}\")"),
        format!("tx.schema().create(\"{ours}\", |table| {{}}); // .drop(\"{ours}\")"),
        format!("db::raw!(\"alter table letters rename to {ours}\")"),
        format!("if is_new {{ tx.schema().drop(\"{ours}\") }}"),
    ] {
        let text = format!("pub async fn migrate() {{ {body} }}\n");
        std::fs::write(app.join(&theirs), text).map_err(|error| error.to_string())?;
        let before = support::tree(&app)?;
        let wanted = [theirs.as_str(), "which `make:crud` did not write"];
        support::refused(&app, &["regenerate"], &wanted)?;
        support::refused(&app, &["regenerate", "--check"], &wanted)?;
        let changed = support::differences(&before, &support::tree(&app)?);
        if !changed.is_empty() {
            return Err(format!("the refusal changed {changed:?}"));
        }
    }
    // A comment frees no name, and a later migration that gives the table another does.
    let renamed = app.join(format!("{folder}/2030_01_01_000000_rename_letters.rs"));
    let rename = format!("tx.schema().rename(\"{ours}\", \"letters\")");
    std::fs::write(
        &renamed,
        format!("//! {rename}\nfn migrate() {{ /* {rename} */ }}\n"),
    )
    .map_err(|error| error.to_string())?;
    support::refused(&app, &["regenerate"], &[&theirs])?;
    std::fs::write(&renamed, format!("fn migrate() {{ {rename} }}\n"))
        .map_err(|error| error.to_string())?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    if sent(&app, folder)?.len() == 2 {
        Ok(())
    } else {
        Err(format!("the module has {:?}", sent(&app, folder)?))
    }
}

#[test]
fn a_module_with_a_long_name_has_short_names_for_its_sent_forms() -> Result<(), String> {
    /// The most bytes of a name that PostgreSQL keeps.
    const MOST: usize = 63;
    let app = support::scratch("crud-sent-long", &support::folder("recipes/module/golden"))?;
    // At the most that fits whole, a byte past it, and two that differ at their ends alone.
    let whole = format!("M{}", "a".repeat(34));
    let past = format!("M{}", "a".repeat(35));
    let one = format!("M{}x", "a".repeat(50));
    let other = format!("M{}y", "a".repeat(50));
    let mut tables = Vec::new();
    for (nth, name) in [&whole, &past, &one, &other].into_iter().enumerate() {
        let module = name.to_lowercase();
        let entity = format!("Leaf{}", ["A", "B", "C", "D"].get(nth).unwrap_or(&"E"));
        support::done(&app, &["make:module", name])?;
        let field = [
            "--field",
            "title:string:60",
            "--field",
            "owner:reference:User",
            "--owner",
            "owner",
        ];
        let make = [&["make:entity", &entity, "--module", &module][..], &field].concat();
        support::done(&app, &make)?;
        support::done(&app, &["make:crud", &entity])?;
        let written = app.join(format!("modules/{module}/src/crud/sent.rs"));
        let text = std::fs::read_to_string(written).map_err(|error| error.to_string())?;
        let table = text
            .split_once("#[model(table = \"")
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(table, _)| table.to_owned())
            .ok_or("the model names no table")?;
        for name in [
            format!("{table}_key_unique"),
            format!("{table}_created_at_index"),
        ] {
            if name.len() > MOST {
                return Err(format!("`{name}` is of {} bytes", name.len()));
            }
        }
        if !text.contains(&format!("\"{table}_key_unique\"")) {
            return Err(format!("{module}: the index is not `{table}_key_unique`"));
        }
        tables.push(table);
    }
    if tables.first() != Some(&format!("{}_crud_sends", whole.to_lowercase())) {
        return Err(format!("a name that fits was shortened: {tables:?}"));
    }
    let count = tables.len();
    tables.sort();
    tables.dedup();
    if tables.len() == count {
        Ok(())
    } else {
        Err(format!("two modules have one table: {tables:?}"))
    }
}
