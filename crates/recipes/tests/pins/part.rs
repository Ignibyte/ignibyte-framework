//! The `service`, `command`, `job`, `notification` and `middleware`
//! recipes: the golden they share, and what each refuses.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the shell recipe's, with one part of each kind and a second
/// middleware.
fn golden() -> PathBuf {
    support::folder("recipes/service/golden")
}

/// The parts, as the trial has them, and a middleware on every request.
const PARTS: [&[&str]; 7] = [
    &[
        "make:service",
        "Digest",
        "--about",
        "Finds what a user has left to do.",
    ],
    &[
        "make:command",
        "SendDigests",
        "--command",
        "digests:send",
        "--about",
        "Queue a digest for each user with an open task.",
    ],
    &[
        "make:job",
        "SendDigest",
        "--about",
        "Sends one user their digest.",
    ],
    &[
        "make:notification",
        "TaskDigest",
        "--about",
        "What a user has left to do.",
    ],
    &[
        "make:notification",
        "Welcome",
        "--to",
        "address",
        "--about",
        "Thanks someone with no account for writing.",
    ],
    &[
        "make:middleware",
        "ServerTiming",
        "--about",
        "Says how long the app took to answer.",
    ],
    &[
        "make:middleware",
        "Served",
        "--on",
        "all",
        "--about",
        "Marks every answer of the app.",
    ],
];

#[test]
fn the_five_part_recipes_match_their_golden() -> Result<(), String> {
    let app = support::scratch("part-golden", &support::folder("recipes/shell/golden"))?;
    for command in PARTS {
        support::done(&app, command)?;
    }
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_part_is_refused_for_what_its_kind_lacks() -> Result<(), String> {
    let app = support::scratch("part-refused", &golden())?;
    let cases: [(&[&str], &[&str]); 13] = [
        (
            &["make:service", "stripe"],
            &["`stripe` is not a part's name", "a part needs `about`"],
        ),
        (
            &["make:job", "Mod", "--about", "x"],
            &["`Mod` names a file Rust keeps"],
        ),
        (
            &["make:command", "Other", "--about", "x"],
            &["a command needs the name it is run by"],
        ),
        (
            &[
                "make:command",
                "Other",
                "--command",
                "Send All",
                "--about",
                "x",
            ],
            &["`Send All` is not a command's name"],
        ),
        (
            &[
                "make:command",
                "Other",
                "--command",
                "digests:send",
                "--about",
                "x",
            ],
            &["the app has a command `digests:send`"],
        ),
        (
            &["make:middleware", "Other", "--on", "api", "--about", "x"],
            &["`on` is what a middleware stands around"],
        ),
        (
            &["make:middleware", "Csp", "--about", "x"],
            &["`src/http/middleware/csp.rs` exists"],
        ),
        (
            &["make:notification", "User", "--about", "x"],
            &["`User` is a type its own file uses"],
        ),
        (
            &["make:job", "Queueable", "--about", "x"],
            &["`Queueable` is a type its own file uses"],
        ),
        (
            &["make:service", "Result", "--about", "x"],
            &["`Result` is a type its own file uses"],
        ),
        (
            &[
                "make:command",
                "Schedule",
                "--command",
                "schedule:all",
                "--about",
                "x",
            ],
            &["`src/console/mod.rs` has a `schedule` already"],
        ),
        (
            &[
                "make:notification",
                "Other",
                "--to",
                "address",
                "--via",
                "mail,app",
                "--about",
                "x",
            ],
            &["`to = \"address\"` is someone with no account, whose notice no inbox keeps"],
        ),
        (
            &[
                "make:notification",
                "Other",
                "--to",
                "someone",
                "--about",
                "x",
            ],
            &["`to = \"someone\"` is no one a notification goes to"],
        ),
    ];
    for (command, reasons) in cases {
        support::refused(&app, command, reasons)?;
    }
    Ok(())
}

#[test]
fn the_last_part_removed_leaves_nothing_that_names_it() -> Result<(), String> {
    let app = support::scratch("part-removed", &golden())?;
    for path in ["parts/digest.service.toml", "src/services/digest.rs"] {
        fs::remove_file(app.join(path)).map_err(|error| format!("{path}: {error}"))?;
    }
    for path in [
        "parts/send_digests.command.toml",
        "src/console/send_digests.rs",
    ] {
        fs::remove_file(app.join(path)).map_err(|error| format!("{path}: {error}"))?;
    }
    support::refused(
        &app,
        &["regenerate", "--check"],
        &["stale src/services/mod.rs", "stale src/console/mod.rs"],
    )?;
    support::done(&app, &["regenerate"])?;
    for path in ["src/services/mod.rs", "src/console/mod.rs"] {
        let text =
            fs::read_to_string(app.join(path)).map_err(|error| format!("{path}: {error}"))?;
        if text.contains("digest") {
            return Err(format!("{path} still names a part that is gone:\n{text}"));
        }
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}

#[test]
fn a_moved_middleware_names_the_line_it_leaves() -> Result<(), String> {
    let app = support::scratch("part-moved", &golden())?;
    support::edit(
        &app,
        "parts/served.middleware.toml",
        "on = \"all\"",
        "on = \"web\"",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "parts/served.middleware.toml: `on` is `web`, and `src/app.rs` still has the line for \
             `all`; take out `middleware.append(crate::http::middleware::served::served);`",
        ],
    )?;
    support::edit(
        &app,
        "src/app.rs",
        "            middleware.append(crate::http::middleware::served::served);\n",
        "",
    )?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}
