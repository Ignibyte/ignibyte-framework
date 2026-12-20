//! The `product`, `capability` and `rule` recipes: the golden they share,
//! and what each refuses.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the seed with a product of two capabilities and a rule.
pub(crate) fn golden() -> PathBuf {
    support::folder("recipes/product/golden")
}

/// The commands that write the golden's model.
pub(crate) const MODEL: [&[&str]; 4] = [
    &[
        "make:product",
        "--promise",
        "Keeps a person's tasks, and says each day what is left.",
        "--audience",
        "One person with more to do than they can remember.",
        "--never",
        "Share a task with another user.",
    ],
    &[
        "make:capability",
        "finish-task",
        "--about",
        "Take a task off the list.",
        "--use",
        "entity:Task",
        "--use",
        "page:tasks/index",
        "--use",
        "route:DELETE /tasks/{id}",
        "--rule",
        "own-tasks",
        "--scenario",
        "from-the-list",
        "--starts",
        "/tasks",
        "--step",
        "open the task \"Call home\"",
        "--step",
        "delete it",
        "--outcome",
        "the task is no longer listed",
    ],
    &[
        "make:capability",
        "send-digest",
        "--about",
        "Mail each user what is left.",
        "--actor",
        "system",
        "--use",
        "command:digests:send",
        "--use",
        "job:SendDigest",
        "--starts",
        "a user has an open task",
        "--step",
        "run digests:send",
        "--outcome",
        "the user has a mail naming the task",
    ],
    &[
        "make:rule",
        "own-tasks",
        "--says",
        "A user sees and changes only their own tasks.",
        "--held-by",
        "scenario:finish-task/from-the-list",
    ],
];

#[test]
fn the_three_product_recipes_match_their_golden() -> Result<(), String> {
    let app = support::scratch("product-golden", &support::seed())?;
    for command in MODEL {
        support::done(&app, command)?;
    }
    support::hold(&golden(), &app)
}

/// Two lines of an app's surface: a page its shell wrote, and one of its own.
pub(crate) const SURFACE: &str = r#"{"kind":"page","name":"welcome","path":"resources/views/pages/welcome.html"}
{"kind":"page","name":"tasks/index","path":"resources/views/pages/tasks/index.html"}
"#;

#[test]
fn a_new_product_says_why_the_pages_of_its_shell_are_untold() -> Result<(), String> {
    let app = support::scratch("product-shell", &support::seed())?;
    fs::write(app.join("surface.jsonl"), SURFACE).map_err(|error| error.to_string())?;
    support::done(&app, &["make:product", "--promise", "x", "--audience", "y"])?;
    let product =
        fs::read_to_string(app.join("product/product.toml")).map_err(|error| error.to_string())?;
    // The task's page is the product's own to tell, and this app has no sign-in.
    let told = ["page:welcome", "tasks/index", "page:sign-in"].map(|name| product.contains(name));
    if told == [true, false, false] {
        Ok(())
    } else {
        Err(format!(
            "`make:product` must leave untold what the shell wrote and the surface has, and \
             nothing else: {product}"
        ))
    }
}

#[test]
fn a_product_is_refused_for_what_it_does_not_say() -> Result<(), String> {
    let app = support::scratch("product-refused", &support::seed())?;
    support::refused(
        &app,
        &["make:product", "--never", " "],
        &[
            "needs `promise`",
            "needs `audience`",
            "each `never` is one line",
        ],
    )?;
    support::refused(
        &app,
        &["make:rule", "own-tasks", "--says", "x", "--held-by", "law"],
        &["`held_by` is `law`: it names the scenario"],
    )?;
    support::refused(
        &app,
        &[
            "make:rule",
            "own-tasks",
            "--says",
            "x",
            "--held-by",
            "scenario:finish-task/x",
        ],
        &["`product/product.toml` is missing", "ignibyte make:product"],
    )
}

#[test]
fn a_product_is_refused_without_the_package_its_scenarios_run_on() -> Result<(), String> {
    let app = support::scratch("product-package", &support::seed())?;
    support::edit(&app, "package.json", "@playwright/test", "playwright")?;
    support::refused(
        &app,
        &["make:product", "--promise", "x", "--audience", "y"],
        &["lacks `@playwright/test`, which the recipe `product` imports"],
    )
}

#[test]
fn the_scenarios_are_refused_a_database_that_is_not_their_own() -> Result<(), String> {
    let app = support::scratch("scenarios-refused", &golden())?;
    support::refused(
        &app,
        &["scenarios"],
        &["`SCENARIO_DATABASE_URL` is not set"],
    )?;
    let own = "postgres://clerk:hidden@127.0.0.1/shop";
    let settings = format!("DATABASE_URL=\"{own}\"\nSCENARIO_DATABASE_URL={own}?sslmode=disable\n");
    fs::write(app.join(".env"), settings).map_err(|error| format!(".env: {error}"))?;
    support::refused(
        &app,
        &["scenarios"],
        &["names the database `shop`, which is the app's own"],
    )?;
    let said = support::run(&app, &["scenarios"])?.stderr;
    if said.contains("hidden") {
        Err(format!("the refusal prints the URL's password: {said}"))
    } else {
        Ok(())
    }
}

#[test]
fn scenarios_by_name_refuse_a_name_the_model_has_not() -> Result<(), String> {
    let app = support::scratch("scenarios-named", &golden())?;
    support::refused(
        &app,
        &["scenarios", "no-such-thing"],
        &[
            "`no-such-thing`: the product model has no capability `no-such-thing`; it has finish-task, send-digest",
        ],
    )?;
    support::refused(
        &app,
        &["scenarios", "send-digest/no-such"],
        &["`send-digest/no-such`: the capability `send-digest` has no scenario `no-such`; it has"],
    )?;
    for times in ["0", "101", "many"] {
        support::refused(
            &app,
            &["scenarios", "send-digest", "--repeat", times],
            &[&format!(
                "`--repeat {times}`: a scenario runs 1 to 100 times"
            )],
        )?;
    }
    // Every name the model has passes on to the database, which this app has not.
    support::refused(
        &app,
        &["scenarios", "send-digest", "--repeat", "3"],
        &["`SCENARIO_DATABASE_URL` is not set"],
    )
}

#[test]
fn a_scenario_added_to_a_capability_gets_its_spec_once() -> Result<(), String> {
    let app = support::scratch("scenario-added", &golden())?;
    let spec = "tests/product/send-digest/nothing-left.spec.ts";
    let file = app.join("product/capabilities/send-digest.toml");
    let held = fs::read_to_string(&file).map_err(|error| error.to_string())?;
    let added = "\n[[scenario]]\nid = \"nothing-left\"\nkind = \"edge\"\nstarts = \"no task is \
                 open\"\nsteps = [\"run digests:send\"]\noutcome = \"the user has no mail\"\n";
    fs::write(&file, held + added).map_err(|error| error.to_string())?;
    let first = support::done(&app, &["regenerate"])?.stdout;
    let text = fs::read_to_string(app.join(spec)).map_err(|error| format!("{spec}: {error}"))?;
    fs::write(app.join(spec), "// The app's.\n").map_err(|error| error.to_string())?;
    support::done(&app, &["regenerate"])?;
    let kept = fs::read_to_string(app.join(spec)).map_err(|error| error.to_string())?;
    let wrote = first.contains(&format!("wrote {spec} (seam)"))
        && first.contains("wrote tests/product/scenarios.ts")
        && text.contains("['no task is open', unwritten]");
    if wrote && kept == "// The app's.\n" {
        Ok(())
    } else {
        Err(format!(
            "the spec must be written once, and then kept: {first}{text}{kept}"
        ))
    }
}

#[test]
fn a_capability_is_refused_for_what_it_lacks() -> Result<(), String> {
    let app = support::scratch("capability-refused", &golden())?;
    let long = "x".repeat(91);
    let cases: [(&[&str], &[&str]); 5] = [
        (
            &["make:capability", "Tasks", "--use", "tasks"],
            &[
                "`Tasks` is not a capability's name",
                "a capability needs `about`",
                "`tasks` is not a thing of the app's",
                "`Tasks` is not a scenario's id",
                "needs `starts`",
                "needs `outcome`",
                "needs `steps`",
            ],
        ),
        (
            &["make:capability", "add-task", "--about", "x"],
            &["a capability needs `uses`"],
        ),
        (
            &["make:capability", "add-task", "--step", &long],
            &["needs `steps`, each one line of at most 90 characters"],
        ),
        (
            &["make:capability", "add-task", "--actor", "Sales_Manager"],
            &["the actor `Sales_Manager` is none: who does it is `anyone`"],
        ),
        (
            MODEL.get(1).copied().unwrap_or_default(),
            &["`product/capabilities/finish-task.toml` exists"],
        ),
    ];
    for (command, reasons) in cases {
        support::refused(&app, command, reasons)?;
    }
    // What a hand may write in the seam is held to the same.
    let path = "product/capabilities/finish-task.toml";
    let file = app.join(path);
    let held = fs::read_to_string(&file).map_err(|error| format!("{path}: {error}"))?;
    let planted = [
        (
            held.replace("\"delete it\"", "\"\""),
            "the scenario `from-the-list` needs `steps`",
        ),
        (
            held.replace("\"primary\"", "\"edge\""),
            "needs a scenario whose `kind` is `primary`",
        ),
        (
            held.replace("\"entity:Task\",", "\"entity:Task\",\"entity:Task\","),
            "`entity:Task` is given twice",
        ),
        (
            held.replace("\"finish-task\"", "\"finish-work\""),
            "whose spec is `product/capabilities/finish-work.toml`",
        ),
        (format!("{held}color = 1\n"), "unknown field `color`"),
    ];
    for (text, reason) in planted {
        fs::write(&file, text).map_err(|error| format!("{path}: {error}"))?;
        support::refused(&app, &["regenerate", "--check"], &[path, reason])?;
    }
    Ok(())
}
