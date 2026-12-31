//! `ignibyte check`: an app's gate. Every check runs to its end, so one
//! red does not hide another, and each prints `=== <name> ===` and a
//! `check-result:` line, as this repository's own gate does.
//!
//! The detectors are `ignibyte-gates`, the binary beside this one: the
//! gates read the recipes and never the reverse, so the edge between them
//! is a child process. Both are built or installed from one source.

use std::env;
use std::iter;
use std::path::Path;

use crate::audit;
use crate::engine::Mode;
use crate::entity::{self, Drops};
use crate::error::Error;
use crate::explain;
use crate::likeness;
use crate::scenarios;
use crate::surface;
use crate::tool;
use crate::trace;
use crate::wiki;

/// The detectors' binary, without the platform's suffix.
const GATES: &str = "ignibyte-gates";

/// The detectors, in order.
const DETECTORS: [&str; 5] = ["markup", "scaffold", "handbuilt", "data", "views"];

/// The checks that are a command of the app's own tools, each with what it
/// runs. They follow the detectors, which need no build.
const TOOLS: [(&str, &str, &[&str]); 4] = [
    ("fmt", "cargo", &["fmt", "--all", "--check"]),
    (
        "clippy",
        "cargo",
        &[
            "clippy",
            "--quiet",
            "--locked",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    ),
    ("types", "npm", &["run", "--silent", "types:check"]),
    ("lint", "npm", &["run", "--silent", "check"]),
];

/// Each check's name, in the order they run.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    iter::once("generated")
        .chain(DETECTORS)
        .chain(["surface", "trace", explain::CHECK])
        .chain(TOOLS.iter().map(|(name, _, _)| *name))
        .chain(["likeness", "scenarios", "audit"])
}

/// Which checks to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Every one.
    All,
    /// Those that hold what was written: all but the scenarios and the audit.
    /// The likeness is one, and needs a database once a page has a draft.
    Static,
}

/// How the checks went, by name, in the order they ran.
#[derive(Debug, Default)]
pub(crate) struct Judged {
    /// Those that passed.
    pub(crate) green: Vec<String>,
    /// Those that did not. Each said why as it ran.
    pub(crate) red: Vec<String>,
}

/// Runs every check on the app at `root`, which is the current folder, and
/// prints each as it goes.
///
/// # Errors
///
/// [`Error::Check`] naming each red check. A check that cannot run, its
/// program missing say, is red.
pub(crate) fn run(root: &Path) -> Result<Vec<String>, Error> {
    let Judged { green, red } = judged(root, Scope::All);
    if red.is_empty() {
        Ok(vec![format!(
            "ignibyte check: green ({} passed)",
            green.len()
        )])
    } else {
        Err(Error::Check {
            count: green.len() + red.len(),
            red,
        })
    }
}

/// Runs the checks of `scope` on the app at `root`, which is the current
/// folder, each to its end, and prints each as it goes.
pub(crate) fn judged(root: &Path, scope: Scope) -> Judged {
    let mut out = Judged::default();
    let mut judge = |name: &str, check: &dyn Fn() -> Result<Vec<String>, Error>| {
        println!("=== {name} ===");
        match check() {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                println!("check-result: {name} passed");
                out.green.push(name.to_owned());
            }
            Err(error) => {
                println!("{error}");
                println!("check-result: {name} failed");
                out.red.push(name.to_owned());
            }
        }
    };
    judge("generated", &|| {
        entity::regenerate(root, Drops::Refused, None, Mode::Check)
    });
    for detector in DETECTORS {
        judge(detector, &|| {
            let gates = env::current_exe()
                .map_err(Error::io("find the running `ignibyte`"))?
                .with_file_name(format!("{GATES}{}", env::consts::EXE_SUFFIX));
            ran(root, &gates.to_string_lossy(), &[detector, "."])
        });
    }
    judge("surface", &|| {
        ran(root, "cargo", &["build", "--quiet", "--locked"])?;
        surface::make(root, None, Mode::Check)
    });
    judge("trace", &|| trace::run(root));
    judge(explain::CHECK, &|| {
        let mut lines = explain::check(root)?;
        match scope {
            // A phase before the documents has the tests of its tree still to come.
            Scope::Static => lines.extend(wiki::told(root)?),
            Scope::All => wiki::held_here(root)?,
        }
        Ok(lines)
    });
    for (name, program, arguments) in TOOLS {
        judge(name, &|| ran(root, program, arguments));
    }
    judge("likeness", &|| likeness::run(root, None));
    if scope == Scope::All {
        judge("scenarios", &|| scenarios::run(root, &[], None));
        judge("audit", &|| audit::run(root));
    }
    out
}

/// Runs `program` in the app; it says what it has to say itself.
fn ran(root: &Path, program: &str, arguments: &[&str]) -> Result<Vec<String>, Error> {
    tool::run(root, program, arguments, &[]).map(|()| Vec::new())
}
