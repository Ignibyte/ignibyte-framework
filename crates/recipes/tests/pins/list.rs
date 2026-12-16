//! The `list`, `form`, `component` and `layout` recipes: the golden they
//! share, what each refuses, and what `regenerate` does with an edit of
//! their specs.

use std::path::PathBuf;

use crate::support;

/// The golden: the crud recipe's, with a list of `Task`, a form, a
/// component and a layout.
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

/// A form anyone may post.
const FORM: &[&str] = &[
    "make:form",
    "Feedback",
    "--access",
    "anyone",
    "--field",
    "topic:enum:question,fault,idea=question",
    "--field",
    "message:text",
    "--field",
    "email:string:120:optional",
    "--field",
    "seen_at:datetime:optional",
    "--field",
    "reply:bool=false",
];

/// A component.
const COMPONENT: &[&str] = &[
    "make:component",
    "Callout",
    "--about",
    "A short note set apart from the text around it.",
];

/// A layout with an optional region.
const LAYOUT: &[&str] = &[
    "make:layout",
    "Focus",
    "--about",
    "A page with one thing to do, and no nav.",
    "--region",
    "header",
    "--region",
    "main",
    "--region",
    "aside:optional",
];

#[test]
fn the_list_form_component_and_layout_recipes_match_their_golden() -> Result<(), String> {
    let app = support::scratch("list-golden", &support::folder("recipes/crud/golden"))?;
    for command in [LIST, FORM, COMPONENT, LAYOUT] {
        support::done(&app, command)?;
    }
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
fn make_form_refuses_a_field_it_has_no_control_for() -> Result<(), String> {
    let app = support::scratch("form-refused", &golden())?;
    support::refused(
        &app,
        &[
            "make:form",
            "Other",
            "--field",
            "note:reference:Note",
            "--field",
            "data:json",
        ],
        &[
            "field `note` is a `reference`, which a form cannot take",
            "field `data` is a `json`, which a form cannot take",
        ],
    )?;
    support::refused(&app, &["make:form", "Other"], &["it has no field"])
}

#[test]
fn make_component_and_make_layout_refuse_what_has_no_use_or_no_main() -> Result<(), String> {
    let app = support::scratch("library-refused", &golden())?;
    support::refused(
        &app,
        &["make:component", "Other"],
        &["a component needs `about`"],
    )?;
    support::refused(
        &app,
        COMPONENT,
        &["`components/callout.component.toml` exists"],
    )?;
    let layout = |rest: &[&'static str]| {
        let mut all = vec!["make:layout", "Other", "--about", "Another."];
        all.extend(rest);
        all
    };
    support::refused(
        &app,
        &layout(&["--region", "aside"]),
        &["it has no required region `main`"],
    )?;
    support::refused(
        &app,
        &layout(&[
            "--region", "main", "--region", "title", "--region", "return", "--region", "main",
        ]),
        &[
            "`title` is not a region's name",
            "`return` is not a region's name",
            "the region `main` is given twice",
        ],
    )
}

#[test]
fn regenerate_carries_an_edit_of_a_list_and_a_form_to_the_generated_files_alone()
-> Result<(), String> {
    let app = support::scratch("list-edited", &golden())?;
    support::edit(
        &app,
        "pages/open_tasks.page.toml",
        "filters = [\"status\", \"done\", \"priority\"]",
        "filters = [\"status\"]",
    )?;
    support::edit(
        &app,
        "pages/feedback.page.toml",
        "message = { type = \"text\" }",
        "message = { type = \"text\", optional = true }",
    )?;
    let before = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    let changed = support::differences(&before, &support::tree(&app)?);
    let expected = [
        "resources/js/forms/feedback.ts",
        "resources/js/lists/open_tasks.ts",
        // Each page carries its spec's hash.
        "resources/js/pages/Feedback.tsx",
        "resources/js/pages/OpenTasks.tsx",
        "src/forms/feedback.rs",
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
    let expected = [
        "entities/.schema/task.toml",
        "resources/js/crud/task.ts",
        "src/crud/task.rs",
    ];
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
