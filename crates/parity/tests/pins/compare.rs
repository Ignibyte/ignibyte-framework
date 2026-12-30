//! What becomes of each case when one thing changes, by `planted/compare/`.

use std::path::Path;

use crate::fiction::Fiction;
use crate::support;
use crate::support::Answer;

/// The branches of the fictional history that can be frozen.
const BRANCHES: [&str; 11] = [
    "same", "divided", "helper", "every", "case", "runner", "rest", "lock", "package", "more",
    "fewer",
];

/// What a profile says of an input nobody has supplied.
const LACKS: &str = r#"
[[absent]]
name = "host"
why = "nobody measured it"
owner = "nobody"
"#;

/// Holds what was said of the case `name` to its file.
fn told(name: &str, answer: &Answer) -> Result<(), String> {
    let path = Path::new(support::CRATE).join(format!("planted/compare/{name}.txt"));
    let code = answer
        .code
        .map_or("none".to_owned(), |code| code.to_string());
    support::held(
        &path,
        &format!("exit {code}\n{}{}", answer.said, answer.fault),
    )
}

/// The complete engine gives its golden, and a later commit of the same tree leaves each
/// case current. Without this, a comparison that always held would pass every other pin.
#[test]
fn a_complete_engine_is_frozen_and_its_cases_are_current() -> Result<(), String> {
    let fiction = Fiction::new("complete")?;
    let out = fiction.root.join("first.json");
    fiction.freeze(&out, &[])?.done()?;
    support::held(&fiction.golden, &support::text(&out)?)?;
    let (same, answer) = fiction.later("same")?;
    answer.done()?;
    let answer = fiction.compare(&fiction.golden, &same)?.done()?;
    if answer.said.contains("3 current, 0 held, 0 stale") {
        Ok(())
    } else {
        Err(format!("each of the 3 cases must be current: {answer:?}"))
    }
}

/// Each branch, compared with the golden.
#[test]
fn one_change_costs_each_case_what_is_written_beside_it() -> Result<(), String> {
    let fiction = Fiction::new("branches")?;
    for branch in BRANCHES {
        let (out, answer) = fiction.later(branch)?;
        answer.done()?;
        told(branch, &fiction.compare(&fiction.golden, &out)?)?;
    }
    let package = fiction.root.join("package.json");
    told("package-with-itself", &fiction.compare(&package, &package)?)
}

/// The same manifest twice, where something is unknown.
#[test]
fn what_is_unknown_holds_every_case() -> Result<(), String> {
    let fiction = Fiction::new("unknown")?;
    let answer = fiction.compare_alone(&fiction.golden, &fiction.golden)?;
    told("not-read-again", &answer)?;
    let given = support::text(&fiction.profile)?;
    let lacks = Fiction {
        profile: fiction.root.join("lacks.toml"),
        golden: fiction.root.join("lacks.json"),
        ..fiction
    };
    support::put(&lacks.profile, &format!("{given}{LACKS}"))?;
    lacks.freeze(&lacks.golden, &[])?.done()?;
    told("absent", &lacks.compare(&lacks.golden, &lacks.golden)?)
}

/// A helper edited on this machine alone.
#[test]
fn a_local_change_is_listed_and_never_current() -> Result<(), String> {
    let fiction = Fiction::new("local")?;
    let edited = "export const word = () => 'one';\n";
    support::put(&fiction.root.join("edit/cases/deep.ts"), edited)?;
    let out = fiction.root.join("local.json");
    let answer = fiction.local("edit", &out)?.done()?;
    if !answer
        .said
        .contains("local change: cases/deep.ts of fiction")
    {
        return Err(format!("the local change must be told: {answer:?}"));
    }
    told("local", &fiction.compare(&fiction.golden, &out)?)?;
    told("local-with-itself", &fiction.compare(&out, &out)?)
}
