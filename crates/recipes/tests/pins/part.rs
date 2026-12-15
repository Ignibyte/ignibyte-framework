//! The `service`, `command`, `job`, `notification` and `middleware`
//! recipes: the golden they share, and what each refuses.

use std::path::PathBuf;

use crate::support;

/// The golden: the shell recipe's, with one part of each kind and a second
/// middleware.
fn golden() -> PathBuf {
    support::folder("recipes/service/golden")
}

/// The parts, as the trial has them, and a middleware on every request.
const PARTS: [&[&str]; 6] = [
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
    let cases: [(&[&str], &[&str]); 7] = [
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
    ];
    for (command, reasons) in cases {
        support::refused(&app, command, reasons)?;
    }
    Ok(())
}
