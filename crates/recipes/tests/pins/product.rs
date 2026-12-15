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
        "page:tasks/Index",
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
fn a_capability_is_refused_for_what_it_lacks() -> Result<(), String> {
    let app = support::scratch("capability-refused", &golden())?;
    let cases: [(&[&str], &[&str]); 4] = [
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
            &["make:capability", "add-task", "--actor", "robot"],
            &["--actor robot: who does it is `anyone`, `user` or `system`"],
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
