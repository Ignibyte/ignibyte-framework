//! A change worked as a run, by the project's own release.

use std::path::Path;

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

/// The commands of a run that are a client's alone, and why.
const CLIENTS: [(&str, &str); 3] = [
    ("guard", "a client's hook asks it, by `ignibyte-pair hook`"),
    ("after", "a client's hook asks it, by `ignibyte-pair hook`"),
    (
        "read",
        "a page counts once it came back to the agent byte for byte, which inside an answer it \
         does not; the agent runs it itself",
    ),
];

/// The other commands of a run, and whether each runs checks, which write what no comparison of
/// the project's files shows.
const COMMANDS: [(&str, bool); 7] = [
    ("start", false),
    ("status", false),
    ("pass", true),
    ("note", false),
    ("reopen", false),
    ("abandon", false),
    ("wall", false),
];

/// The commands that write nothing.
const READS: [&str; 2] = ["status", "wall"];

/// Whether the command `word` of a run writes nothing.
pub(super) fn is_read(word: &str) -> bool {
    READS.contains(&word)
}

/// `workflow`.
pub(super) fn run(prefix: &Path, request: &Request, report: &mut Report) -> Result<(), Fault> {
    let project = needed(request.project.as_deref(), "project")?;
    let arguments = needed(request.arguments.as_deref(), "arguments")?;
    let word = arguments.first().map(String::as_str).unwrap_or_default();
    if let Some((_, why)) = CLIENTS.iter().find(|(name, _)| *name == word) {
        return Err(usage(format!("`wf {word}` is not asked for here: {why}")));
    }
    let Some((_, has_checks)) = COMMANDS.iter().find(|(name, _)| *name == word) else {
        let names: Vec<&str> = COMMANDS.iter().map(|(name, _)| *name).collect();
        return Err(usage(format!(
            "`workflow` runs `{}`, and that word comes first",
            names.join("`, `")
        )));
    };
    if arguments
        .iter()
        .any(|one| one == "--root" || one.starts_with("--root="))
    {
        return Err(usage(
            "`--root` is not taken here: the folder is the project's",
        ));
    }
    let is_read = is_read(word);
    let its_use = if is_read { Use::Reads } else { Use::Writes };
    let site = Site::open(prefix, project, request.engine.as_deref(), its_use, report)?;
    let before = Tree::of(site.root())?;
    let surroundings = Surroundings::of(/* is_offline */ false, site.root());
    if *has_checks || word == "start" {
        surroundings.compiler(site.root(), report)?;
    }
    if *has_checks {
        surroundings.node(site.root(), report)?;
    }
    let mut given = vec!["wf".to_owned()];
    given.extend_from_slice(arguments);
    let effect = report.effect();
    let ran = site.run(&given, &surroundings, report, Effect::Written, run::whole);
    let reached = report.effect();
    let changed = changed(&before, site.root(), effect, report)?;
    if *has_checks {
        report.raise(reached);
    }
    report.result(json!({ "changed": changed, "lock": site.lock() }));
    if ran?.is_good() {
        Ok(())
    } else {
        Err(Fault::new(
            Word::Failed,
            format!("`wf {word}` was refused by the release, which says why under `started`"),
        ))
    }
}
