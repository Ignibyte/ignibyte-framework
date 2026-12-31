//! A recipe of the project's own release, run or previewed.

use std::path::Component;
use std::path::Path;

use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use serde_json::Value;
use serde_json::json;

use crate::fault::Fault;
use crate::fault::Word;
use crate::operation::changed;
use crate::operation::needed;
use crate::report::Effect;
use crate::report::Report;
use crate::request::Request;
use crate::request::usage;
use crate::run;
use crate::site::Site;
use crate::site::Use;
use crate::surroundings::Surroundings;
use crate::tree::Tree;

/// What a preview is, in the release's own words.
const WRITES: &str = "ignibyte.writes/1";

/// The options that would lead a command to another folder or to another program, and why each
/// is not taken.
const REFUSED: [(&str, &str); 4] = [
    ("--root", "the folder is the project's"),
    ("--bin", "the program is the project's own"),
    ("--dry-run", "a preview is asked for with `preview`"),
    ("--json", "a preview is asked for with `preview`"),
];

/// The option by which a file is read.
const FROM: &str = "--from";

/// Whether the option `name` is in `argument`, alone or with its value.
fn is_option(argument: &str, name: &str) -> bool {
    argument
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}

/// The words of the command that `arguments` begin with, once it is one that may be run.
fn command(arguments: &[String], is_preview: bool) -> Result<usize, Fault> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (count, has_preview) = match words.as_slice() {
        [one, ..]
            if one
                .strip_prefix("make:")
                .is_some_and(|name| !name.is_empty()) =>
        {
            (1, true)
        }
        ["regenerate", ..] => (1, true),
        ["look", "own", ..] => (2, true),
        ["remove:page" | "surface", ..] => (1, false),
        _ => {
            return Err(usage(
                "`scaffold` runs `make:…`, `regenerate`, `remove:page`, `look own` and `surface`, \
                 and that word comes first",
            ));
        }
    };
    if is_preview && !has_preview {
        return Err(usage(format!(
            "`{}` has no preview; ask for it without one",
            words.first().copied().unwrap_or_default()
        )));
    }
    Ok(count)
}

/// Refuses the arguments that are not this caller's to give, whatever the project is.
fn allowed(arguments: &[String]) -> Result<(), Fault> {
    for argument in arguments {
        if let Some((name, why)) = REFUSED.iter().find(|(name, _)| is_option(argument, name)) {
            return Err(usage(format!("`{name}` is not taken here: {why}")));
        }
    }
    Ok(())
}

/// Holds every file that `arguments` name to the project at `root`.
fn held(arguments: &[String], root: &Path) -> Result<(), Fault> {
    for (at, argument) in arguments.iter().enumerate() {
        // Of an export it is a dashboard's name, and of a draft a file.
        if is_option(argument, FROM) && arguments.first().is_some_and(|one| one == "make:vibe") {
            let after = arguments.get(at + 1).map(String::as_str);
            let file = argument
                .strip_prefix("--from=")
                .or(after)
                .unwrap_or_default();
            inside(root, Path::new(file))?;
        }
    }
    Ok(())
}

/// Refuses the file `file` when it is not one inside `root`.
fn inside(root: &Path, file: &Path) -> Result<(), Fault> {
    let is_below = file
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let path = root.join(file);
    if is_below && path.canonicalize().is_ok_and(|to| to.starts_with(root)) {
        return Ok(());
    }
    Err(Refusal::new(
        Its::UnsafePath,
        format!(
            "`{}` is no file inside the project; put it there first",
            file.display()
        ),
    )
    .into())
}

/// `scaffold`.
pub(super) fn run(prefix: &Path, request: &Request, report: &mut Report) -> Result<(), Fault> {
    let project = needed(request.project.as_deref(), "project")?;
    let arguments = needed(request.arguments.as_deref(), "arguments")?;
    let is_preview = request.preview.unwrap_or_default();
    let words = command(arguments, is_preview)?;
    let its_use = if is_preview { Use::Reads } else { Use::Writes };
    allowed(arguments)?;
    let site = Site::open(prefix, project, request.engine.as_deref(), its_use, report)?;
    held(arguments, site.root())?;
    let before = Tree::of(site.root())?;
    let surroundings = Surroundings::of(/* is_offline */ false, site.root());
    // What is generated is formatted by the project's own toolchain.
    surroundings.compiler(site.root(), report)?;
    let mut given = arguments.to_vec();
    if is_preview {
        // Before any `--` of the caller's, after which they would be names.
        for flag in ["--json", "--dry-run"] {
            given.insert(words, flag.to_owned());
        }
    }
    let runs = if is_preview {
        run::document
    } else {
        run::whole
    };
    let effect = report.effect();
    let ran = site.run(&given, &surroundings, report, Effect::Written, runs);
    let changed = changed(&before, site.root(), effect, report)?;
    let ran = ran?;
    let writes: Option<Value> = is_preview
        .then(|| serde_json::from_str(&ran.text).ok())
        .flatten();
    let is_written = is_preview && !changed.is_empty();
    report.result(json!({ "changed": changed, "lock": site.lock(), "writes": writes }));
    let command = arguments.first().map_or("", String::as_str);
    if !ran.is_good() {
        return Err(Fault::new(
            Word::Failed,
            format!("`{command}` was refused by the release, which says why under `started`"),
        ));
    }
    if is_written {
        return Err(Fault::new(
            Word::Failed,
            format!("the preview of `{command}` changed the project; see `changed`"),
        ));
    }
    let is_writes = writes
        .as_ref()
        .is_some_and(|writes| writes.get("schema").and_then(Value::as_str) == Some(WRITES));
    if is_preview && !is_writes {
        return Err(Fault::new(
            Word::Failed,
            format!("the preview of `{command}` is no `{WRITES}`"),
        ));
    }
    Ok(())
}
