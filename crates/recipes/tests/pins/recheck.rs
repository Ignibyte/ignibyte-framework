//! What the recheck of 2026-12-15 found in the engine and the specs: each
//! fault planted, and held to its refusal or its right answer.

use std::fs;
use std::path::Path;

use crate::support;

/// The shell's golden: an app with no entity.
fn shell(name: &str) -> Result<std::path::PathBuf, String> {
    support::scratch(name, &support::folder("recipes/shell/golden"))
}

/// The text of the app's file `path`.
fn read(app: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(app.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

/// Takes the app's file `path` away.
fn remove(app: &Path, path: &str) -> Result<(), String> {
    fs::remove_file(app.join(path)).map_err(|error| format!("cannot remove {path}: {error}"))
}

/// Holds the app's file `path` to having `wanted` in it.
fn holds(app: &Path, path: &str, wanted: &str) -> Result<(), String> {
    let text = read(app, path)?;
    if text.contains(wanted) {
        Ok(())
    } else {
        Err(format!("{path} does not hold `{wanted}`:\n{text}"))
    }
}

/// `make:entity` for `Task`, with a title and what else is `given`.
fn task(app: &Path, given: &[&str]) -> Result<(), String> {
    let command = ["make:entity", "Task", "--field", "title:string"];
    support::done(app, &[&command[..], given].concat()).map(|_| ())
}

#[test]
fn an_entity_is_refused_a_name_or_a_table_that_is_taken() -> Result<(), String> {
    let app = shell("recheck-names")?;
    let cases: [(&str, &str, &str); 7] = [
        ("User", "people", "`User` is a name the generated files use"),
        (
            "Decimal",
            "sums",
            "`Decimal` is a name the generated files use",
        ),
        (
            "Search",
            "searches",
            "`Search` is a name the generated files use",
        ),
        (
            "Fields",
            "fields",
            "`resources/js/types/fields.ts` exists, which `make:entity Fields` would write over",
        ),
        (
            "Match",
            "matches",
            "`name` is `Match`, whose module `match` is a Rust keyword",
        ),
        (
            "Job",
            "jobs",
            "`table` is `jobs`, which Laravel's own migrations make",
        ),
        (
            "Session",
            "sessions",
            "`table` is `sessions`, which Laravel's own migrations make",
        ),
    ];
    for (name, table, reason) in cases {
        let command = ["make:entity", name, "--table", table, "--field", "a:string"];
        support::refused(&app, &command, &[reason])?;
    }
    Ok(())
}

#[test]
fn a_field_or_an_index_the_database_cannot_have_is_refused() -> Result<(), String> {
    let app = shell("recheck-bounds")?;
    let cases: [(&[&str], &str); 9] = [
        (
            &["--field", "find_many:string"],
            "`find_many` is a function `#[model]` generates",
        ),
        (
            &["--field", "a:string:20000000"],
            "has `max = 20000000`, which is not 1 to 10485760",
        ),
        (&["--field", "a:string:0"], "has `max = 0`"),
        (
            &["--field", "a:decimal:300,2"],
            "needs `precision` of 1 to 255",
        ),
        (
            &["--field", "a:string:3=four"],
            "has a `default` that a string cannot take",
        ),
        (
            &["--field", "a:json", "--index", "a"],
            "an index names `a`, a `json`",
        ),
        (
            &["--field", "a:int", "--index", "a", "--unique", "a"],
            "two indexes are over `a`",
        ),
        (
            &["--field", "a:int", "--index", "a,a"],
            "an index names `a` twice",
        ),
        (
            &["--field", "a:bigint=99999999999999999999"],
            "is not a whole number",
        ),
    ];
    for (given, reason) in cases {
        support::refused(&app, &[&["make:entity", "Task"], given].concat(), &[reason])?;
    }
    Ok(())
}

#[test]
fn two_enums_of_one_name_are_refused() -> Result<(), String> {
    let app = shell("recheck-enums")?;
    task(&app, &["--field", "item_kind:enum:a,b"])?;
    support::refused(
        &app,
        &["make:entity", "TaskItem", "--field", "kind:enum:a,b"],
        &["makes the enum `TaskItemKind`, which is entities/task.entity.toml's too"],
    )
}

#[test]
fn an_on_delete_left_out_is_no_change() -> Result<(), String> {
    let app = shell("recheck-on-delete")?;
    task(&app, &["--field", "author:reference:User"])?;
    support::edit(
        &app,
        "entities/task.entity.toml",
        ", on_delete = \"restrict\"",
        "",
    )?;
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn a_reference_made_optional_restates_no_constraint() -> Result<(), String> {
    const SPEC: &str = "entities/task.entity.toml";
    let app = shell("recheck-optional")?;
    task(
        &app,
        &[
            "--field",
            "author:reference:User",
            "--at",
            "2026_01_01_000000",
        ],
    )?;
    support::edit(
        &app,
        SPEC,
        "on_delete = \"restrict\" }",
        "on_delete = \"restrict\", optional = true }\nviews = { type = \"bigint\", default = 5000000000 }",
    )?;
    support::done(&app, &["regenerate", "--at", "2026_01_02_000000"])?;
    let path = "database/migrations/2026_01_02_000000_alter_tasks_table.rs";
    holds(
        &app,
        path,
        "table.foreign_id(\"author_id\").nullable().change();",
    )?;
    holds(&app, path, ".default(5000000000_i64)")
}

#[test]
fn a_column_that_would_hold_less_is_no_alter() -> Result<(), String> {
    const SPEC: &str = "entities/task.entity.toml";
    let app = shell("recheck-narrow")?;
    task(
        &app,
        &[
            "--field",
            "body:text",
            "--field",
            "cost:decimal:10,2",
            "--field",
            "state:enum:open,done",
            "--field",
            "author:reference:User",
            "--index",
            "title",
        ],
    )?;
    // The reference's own index goes with it, and is not what is judged.
    support::edit(
        &app,
        SPEC,
        "[[index]]\nfields = [\"author\"]\nunique = false\n",
        "",
    )?;
    let spec = read(&app, SPEC)?;
    let cases = [
        (
            "title = { type = \"string\" }",
            "title = { type = \"string\", max = 40 }",
            "has its `max` cut from 255 to 40",
        ),
        (
            "body = { type = \"text\" }",
            "body = { type = \"string\" }",
            "becomes a `string` of at most 255 characters",
        ),
        (
            "precision = 10, scale = 2",
            "precision = 10, scale = 4",
            "has fewer digits on one side of its point",
        ),
        (
            "[\"open\", \"done\"]",
            "[\"open\"]",
            "loses the value `done`",
        ),
        (
            "author = { type = \"reference\", to = \"User\", on_delete = \"restrict\" }",
            "author_id = { type = \"bigint\", default = 0 }",
            "field `author_id` is added with the column `author_id`, which the removed field \
             `author` still holds",
        ),
    ];
    for (from, to, reason) in cases {
        support::edit(&app, SPEC, from, to)?;
        support::refused(&app, &["regenerate", "--allow-drop"], &[reason])?;
        fs::write(app.join(SPEC), &spec).map_err(|error| format!("{SPEC}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_hand_written_model_s_table_is_the_one_it_names() -> Result<(), String> {
    let app = shell("recheck-table")?;
    fs::write(
        app.join("src/models/person.rs"),
        "#[model(table = \"staff\")]\npub struct Person {}\n",
    )
    .map_err(|error| error.to_string())?;
    task(
        &app,
        &[
            "--field",
            "by:reference:Person",
            "--at",
            "2026_01_01_000000",
        ],
    )?;
    holds(
        &app,
        "database/migrations/2026_01_01_000000_create_tasks_table.rs",
        ".references(\"staff\")",
    )
}

#[test]
fn a_region_that_lost_its_end_is_refused() -> Result<(), String> {
    const FILE: &str = "src/models/mod.rs";
    let app = shell("recheck-region")?;
    task(&app, &[])?;
    let text = read(&app, FILE)?;
    fs::write(
        app.join(FILE),
        text.replace("// @generated:end\n", "pub mod by_hand;\n"),
    )
    .map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate"],
        &["`src/models/mod.rs` has the line `// @generated:begin ignibyte models` and no"],
    )
}

#[test]
fn a_write_that_fails_leaves_the_app_as_it_was() -> Result<(), String> {
    let app = shell("recheck-whole")?;
    // Planted: a file where the recipe needs a folder.
    fs::write(app.join("entities"), "").map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["make:entity", "Task", "--field", "title:string"],
        &["cannot"],
    )
}

#[test]
fn a_crud_and_a_page_never_want_one_file_or_path() -> Result<(), String> {
    let app = shell("recheck-paths")?;
    support::done(&app, &["make:page", "Tasks", "--path", "/all-tasks"])?;
    task(
        &app,
        &["--field", "owner:reference:User", "--owner", "owner"],
    )?;
    support::refused(
        &app,
        &["make:crud", "Task"],
        &["`src/http/handlers/tasks.rs` exists, which `make:crud Task` would write"],
    )?;
    support::done(&app, &["make:page", "Plans", "--path", "/plans/next"])?;
    support::refused(
        &app,
        &["make:entity", "Plan", "--field", "title:string"],
        &["the path `/plans/next` is under `/plans`, an entity's table"],
    )
}

#[test]
fn a_list_made_before_its_crud_is_current_after_it() -> Result<(), String> {
    let app = shell("recheck-list")?;
    task(
        &app,
        &["--field", "owner:reference:User", "--owner", "owner"],
    )?;
    support::done(&app, &["make:list", "Todo", "--entity", "Task"])?;
    support::done(&app, &["make:crud", "Task"])?;
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

/// The entity's table is its name, and its default has a quote in it.
#[test]
fn an_entity_whose_plural_is_its_name_has_a_crud() -> Result<(), String> {
    let app = shell("recheck-news")?;
    support::done(
        &app,
        &[
            "make:entity",
            "News",
            "--table",
            "news",
            "--field",
            "title:string=It's new",
            "--field",
            "owner:reference:User",
            "--owner",
            "owner",
        ],
    )?;
    support::done(&app, &["make:crud", "News"])?;
    holds(&app, "src/crud/mod.rs", "handlers::news::index")?;
    holds(&app, "resources/js/crud/news.ts", "default: \"It's new\",")?;
    Ok(())
}

#[test]
fn the_crud_of_an_entity_named_as_a_shared_file_is_refused() -> Result<(), String> {
    let app = shell("recheck-shared")?;
    for (entity, file) in [("Core", "core"), ("Database", "database")] {
        support::done(
            &app,
            &[
                "make:entity",
                entity,
                "--field",
                "title:string",
                "--field",
                "owner:reference:User",
                "--owner",
                "owner",
            ],
        )?;
        support::refused(
            &app,
            &["make:crud", entity],
            &[&format!(
                "its crud would be `src/crud/{file}.rs`, which every crud shares"
            )],
        )?;
    }
    Ok(())
}

#[test]
fn the_last_of_a_kind_removed_leaves_nothing_that_names_it() -> Result<(), String> {
    let app = shell("recheck-last")?;
    task(
        &app,
        &["--field", "owner:reference:User", "--owner", "owner"],
    )?;
    support::done(&app, &["make:crud", "Task"])?;
    support::done(&app, &["make:list", "Todo", "--entity", "Task"])?;
    for path in [
        "pages/todo.page.toml",
        "src/http/handlers/todo.rs",
        "src/lists/todo.rs",
        "src/crud/task.rs",
        "src/http/handlers/tasks.rs",
        "entities/task.entity.toml",
        "entities/.schema/task.toml",
        "src/models/task.rs",
    ] {
        remove(&app, path)?;
    }
    support::done(&app, &["regenerate"])?;
    for path in [
        "src/models/mod.rs",
        "src/crud/mod.rs",
        "src/lists/mod.rs",
        "src/routes/pages.rs",
        "src/http/handlers/mod.rs",
    ] {
        let text = read(&app, path)?.to_lowercase();
        if text.contains("task") || text.contains("todo") {
            return Err(format!("{path} still names what is gone:\n{text}"));
        }
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn a_list_for_everyone_shows_no_owner_s_rows() -> Result<(), String> {
    let app = shell("recheck-everyone")?;
    let owned = ["--field", "owner:reference:User", "--owner", "owner"];
    task(&app, &owned)?;
    support::done(
        &app,
        &[
            "make:entity",
            "Report",
            "--field",
            "title:string",
            "--field",
            "task:reference:Task",
        ],
    )?;
    support::refused(
        &app,
        &[
            "make:list",
            "Reports",
            "--entity",
            "Report",
            "--column",
            "title",
            "--column",
            "task",
        ],
        &["the column or filter `task` is a `Task`, whose rows are their owners'"],
    )
}

#[test]
fn each_reference_of_a_new_entity_has_an_index() -> Result<(), String> {
    let app = shell("recheck-indexes")?;
    let path = "database/migrations/2099_01_01_000000_create_tasks_table.rs";
    for name in ["Person", "Team"] {
        support::done(&app, &["make:entity", name, "--field", "name:string"])?;
    }
    task(
        &app,
        &[
            "--field",
            "by:reference:Person",
            "--field",
            "to:reference:Team:optional",
            "--field",
            "owner:reference:User",
            "--owner",
            "owner",
            "--unique",
            "to,title",
            "--at",
            "2099_01_01_000000",
        ],
    )?;
    holds(&app, path, "table.index([\"owner_id\", \"created_at\"]);")?;
    holds(&app, path, "table.index([\"by_id\"]);")?;
    if read(&app, path)?.contains("table.index([\"to_id\"]") {
        return Err("a unique index that starts with the reference serves it".to_owned());
    }
    support::done(&app, &["make:crud", "Task"])?;
    holds(
        &app,
        "src/crud/task.rs",
        "Some(\"tasks_to_id_title_unique\")",
    )
}
