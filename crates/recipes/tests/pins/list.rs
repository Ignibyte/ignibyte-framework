//! The `list` recipe: its golden, what it refuses, and what `regenerate` does
//! with an edit of its spec, and of an entity's own list.

use std::path::PathBuf;

use crate::support;

/// The golden: the crud recipe's, with a list of `Task`.
fn golden() -> PathBuf {
    support::folder("recipes/list/golden")
}

/// A list of the user's tasks, by what is due first.
const LIST: &[&str] = &[
    "make:list",
    "OpenTasks",
    "--entity",
    "Task",
    "--column",
    "title",
    "--column",
    "due",
    "--column",
    "status",
    "--filter",
    "status",
    "--filter",
    "done",
    "--filter",
    "priority",
    "--search",
    "title",
    "--sort",
    "title",
    "--sort",
    "due",
    "--total",
    "count",
    "--total",
    "sum:budget",
    "--order",
    "due",
    "--per-page",
    "5",
];

#[test]
fn the_list_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("list-golden", &support::folder("recipes/crud/golden"))?;
    support::done(&app, LIST)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn make_list_refuses_what_is_not_a_list() -> Result<(), String> {
    let app = support::scratch("list-refused", &golden())?;
    let list = |rest: &[&'static str]| {
        let mut all = vec!["make:list", "Other"];
        all.extend(rest);
        all
    };
    support::refused(&app, &list(&[]), &["name it with `--entity <Entity>`"])?;
    support::refused(
        &app,
        &list(&["--entity", "Nothing"]),
        &["the app has no entity `Nothing`"],
    )?;
    support::refused(
        &app,
        &list(&["--entity", "Task", "--access", "anyone"]),
        &["the rows of `Task` are their owners'"],
    )?;
    support::refused(
        &app,
        &list(&[
            "--entity",
            "Task",
            "--column",
            "nothing",
            "--filter",
            "details",
            "--search",
            "due",
            "--sort",
            "budget",
            "--total",
            "sum:title",
            "--order",
            "details",
            "--per-page",
            "0",
        ]),
        &[
            "the column `nothing` is no field of `Task`",
            "the filter `details` is a `text`",
            "the searched field `due` is a `date`",
            "the sort `budget` is no column",
            "the total `title` is a `string`",
            "the order `details` is not one",
            "`per_page` is 0",
        ],
    )?;
    support::refused(
        &app,
        &list(&["--entity", "Task", "--path", "/open-tasks"]),
        &["the path `/open-tasks` is pages/open_tasks.page.toml's"],
    )?;
    let modules = support::scratch("list-module", &support::folder("recipes/module/golden"))?;
    support::refused(
        &modules,
        &list(&["--entity", "Book"]),
        &["`Book` is the module `library`'s"],
    )
}

#[test]
fn regenerate_carries_an_edit_of_a_list_to_the_generated_files_alone() -> Result<(), String> {
    let app = support::scratch("list-edited", &golden())?;
    support::edit(
        &app,
        "pages/open_tasks.page.toml",
        "filters = [\"status\", \"done\", \"priority\"]",
        "filters = [\"status\"]",
    )?;
    let before = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    let changed = support::differences(&before, &support::tree(&app)?);
    let expected = [
        // The page carries its spec's hash.
        "resources/views/pages/open-tasks.html",
        "src/lists/open_tasks.rs",
    ];
    let named = |line: &String| expected.iter().any(|path| line.contains(path));
    if changed.len() == expected.len() && changed.iter().all(named) {
        Ok(())
    } else {
        Err(changed.join("\n"))
    }
}

#[test]
fn an_entity_says_how_its_crud_lists_its_rows() -> Result<(), String> {
    let app = support::scratch("list-own", &golden())?;
    let spec = "entities/task.entity.toml";
    let own = "[list]\ncolumns = [\"title\", \"budget\"]\nfilters = [\"budget\"]\nsort = [\"budget\"]\n\
               totals = [\"sum:budget\"]\n\n[fields]\n";
    support::edit(&app, spec, "[fields]\n", own)?;
    let before = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    let changed = support::differences(&before, &support::tree(&app)?);
    // No column changed, so there is no migration and no seam is touched.
    let expected = ["entities/.schema/task.toml", "src/crud/task.rs"];
    let named = |line: &String| expected.iter().any(|path| line.contains(path));
    if changed.len() != expected.len() || !changed.iter().all(named) {
        return Err(changed.join("\n"));
    }
    support::edit(
        &app,
        spec,
        "filters = [\"budget\"]",
        "filters = [\"nothing\"]\nentity = \"Note\"",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "the filter `nothing` is no field of `Task`",
            "its `[list]` names an `entity`",
        ],
    )
}

#[test]
fn an_entity_that_a_page_lists_may_have_no_link_of_its_own() -> Result<(), String> {
    let app = support::scratch("list-nav", &golden())?;
    let nav = |app: &std::path::Path| {
        let written = support::tree(app)?.remove("src/page/nav.rs");
        let text = written.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        text.ok_or_else(|| "the app has no `src/page/nav.rs`".to_owned())
    };
    let both = nav(&app)?;
    if !both.contains("\"/tasks\"") || !both.contains("\"/open-tasks\"") {
        return Err(format!("the nav has not both lists:\n{both}"));
    }
    support::edit(
        &app,
        "entities/task.entity.toml",
        "[fields]\n",
        "nav = false\n\n[fields]\n",
    )?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    let one = nav(&app)?;
    if one.contains("\"/tasks\"") || !one.contains("\"/open-tasks\"") {
        return Err(format!("the nav has not the page's list alone:\n{one}"));
    }
    Ok(())
}
