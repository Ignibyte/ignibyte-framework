//! The app's stylesheet and program built here, and the program told by its bytes, but only when
//! nothing it was built from changed on the way.

use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::sha256_of;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;

use crate::fault::Fault;
use crate::fault::Word;
use crate::operation::needed;
use crate::report::Diagnostic;
use crate::report::Effect;
use crate::report::Report;
use crate::report::told;
use crate::request::Request;
use crate::run;
use crate::site::Site;
use crate::site::Use;
use crate::surroundings::Surroundings;
use crate::tree::Tree;

/// How the release begins to say which generated files differ.
const DIFFERS: &str = "generated files differ from what";

/// How the id of a package of this machine's own begins, in cargo's words.
const LOCAL: &str = "path+file:";

/// What cargo builds.
const ARGUMENTS: [&str; 3] = ["build", "--locked", "--message-format=json"];

/// One line of cargo's.
#[derive(Debug, Deserialize)]
struct Line {
    reason: String,
    #[serde(default)]
    package_id: String,
    #[serde(default)]
    manifest_path: PathBuf,
    target: Option<Target>,
    message: Option<Message>,
    executable: Option<PathBuf>,
}

/// What of a package was built.
#[derive(Debug, Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
}

/// What the compiler says.
#[derive(Debug, Deserialize)]
struct Message {
    #[serde(rename = "message")]
    says: String,
    level: String,
    code: Option<Code>,
    #[serde(default)]
    spans: Vec<Span>,
}

/// The compiler's name for it.
#[derive(Debug, Deserialize)]
struct Code {
    code: String,
}

/// Where it is.
#[derive(Debug, Deserialize)]
struct Span {
    file_name: PathBuf,
    line_start: u64,
    is_primary: bool,
}

impl Line {
    /// The diagnostic it is, if it is one: a file and a line when it is in the project at
    /// `root`, and else its package alone, with no path of this machine.
    fn diagnostic(&self, root: &Path) -> Option<Diagnostic> {
        let its = self.message.as_ref()?;
        // The compiler's own sums have no place, and say nothing new.
        let is_sum = its.spans.is_empty() && its.code.is_none();
        if !matches!(its.level.as_str(), "error" | "warning") || is_sum {
            return None;
        }
        let mut one = Diagnostic {
            level: its.level.clone(),
            says: its.says.clone(),
            code: its.code.as_ref().map(|code| code.code.clone()),
            ..Diagnostic::default()
        };
        if self.manifest_path.starts_with(root) {
            let span = its.spans.iter().find(|span| span.is_primary);
            let place = span.map(|span| (root.join(&span.file_name), span.line_start));
            if let Some((file, line)) = place.filter(|(file, _)| file.starts_with(root)) {
                one.file = Some(told(&file, root));
                one.line = Some(line);
            }
        } else {
            one.package = self.target.as_ref().map(|target| target.name.clone());
        }
        Some(one)
    }
}

/// `build`.
pub(super) fn run(prefix: &Path, request: &Request, report: &mut Report) -> Result<(), Fault> {
    let project = needed(request.project.as_deref(), "project")?;
    let site = Site::open(
        prefix,
        project,
        request.engine.as_deref(),
        Use::Writes,
        report,
    )?;
    let root = site.root();
    let before = Tree::of(root)?;
    let surroundings = Surroundings::of(request.offline.unwrap_or_default(), root);
    let cargo = surroundings.compiler(root, report)?;
    let npm = surroundings.node(root, report)?;
    // The lock that was held to the record is the one that is built with.
    let lock = root.join(&site.reading.lock.path);
    if sha256_of(&lock)?.as_ref() != Some(&site.reading.lock.sha256) {
        return Err(moved(std::slice::from_ref(&site.reading.lock.path), report));
    }
    generated(&site, &surroundings, report)?;
    let style = tool(&npm, &["run", "build"], root, &surroundings);
    let styled = run::whole(report, "npm", None, style, Effect::Written)?;
    if !styled.is_good() {
        return Err(Fault::new(
            Word::Failed,
            "`npm run build` failed, and says why under `started`",
        ));
    }
    let compile = tool(&cargo, &ARGUMENTS, root, &surroundings);
    let ran = run::document(report, "cargo", None, compile, Effect::Written)?;
    // A line that is not cargo's is a build script's.
    let lines: Vec<Line> = ran
        .text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    for line in &lines {
        if let Some(one) = line.diagnostic(root) {
            report.diagnose(one);
        }
    }
    if !ran.is_good() {
        return Err(Fault::new(
            Word::Failed,
            "`cargo build --locked` failed; see `diagnostics`, and what it said under `started`",
        ));
    }
    let binaries = binaries(&lines, root)?;
    // Last, so that the bytes that were hashed are of what was there all along.
    let changed = before.touched(&Tree::of(root)?);
    if !changed.is_empty() {
        return Err(moved(&changed, report));
    }
    report.result(json!({
        "inputs": before.digest(),
        "lock": site.reading.lock.sha256,
        "binaries": binaries,
    }));
    Ok(())
}

/// `path`, to be started with `arguments` in `root`.
fn tool(path: &Path, arguments: &[&str], root: &Path, surroundings: &Surroundings) -> Command {
    let mut command = Command::new(path);
    command.args(arguments).current_dir(root);
    surroundings.give(&mut command);
    command
}

/// The fault of a build whose inputs `changed` on the way: no program is told.
fn moved(changed: &[String], report: &mut Report) -> Fault {
    for path in changed {
        report.diagnose(Diagnostic {
            file: Some(path.clone()),
            ..Diagnostic::error("changed while it was built")
        });
    }
    Refusal::new(
        Its::Changed,
        "the project changed while it was built, so what was built is of no one state of it; \
         build it again",
    )
    .into()
}

/// Holds what is generated to its specs, by the release.
fn generated(site: &Site, surroundings: &Surroundings, report: &mut Report) -> Result<(), Fault> {
    let asked = ["regenerate".to_owned(), "--check".to_owned()];
    let ran = site.run(&asked, surroundings, report, Effect::Read, run::whole)?;
    if ran.is_good() {
        return Ok(());
    }
    let mut lines = ran.text.lines();
    if !lines.any(|line| line.contains(DIFFERS)) {
        return Err(Fault::new(
            Word::Failed,
            "the release could not tell what is generated, and says why under `started`",
        ));
    }
    for line in lines {
        let line = line.trim();
        report.diagnose(Diagnostic {
            file: drifted(line),
            ..Diagnostic::error(line)
        });
    }
    Err(Fault::new(
        Word::GeneratedDiffers,
        "a generated file is not what its spec writes; `scaffold` `regenerate`, and look at what \
         it changes",
    ))
}

/// The file that a line of the release's says is behind: its second word, after how it is.
fn drifted(line: &str) -> Option<String> {
    let (how, rest) = line.split_once(' ')?;
    if !["stale", "missing", "unwired", "behind"].contains(&how) {
        return None;
    }
    let path = rest.split(' ').next()?.trim_end_matches(':');
    // One line tells of a migration by its table, and names no file.
    path.contains(['/', '.']).then(|| path.to_owned())
}

/// The programs of the project at `root` that `lines` tell of, each by its bytes.
fn binaries(lines: &[Line], root: &Path) -> Result<Vec<Value>, Fault> {
    let built = || {
        lines
            .iter()
            .filter(|line| line.reason == "compiler-artifact")
    };
    let outside = built()
        .find(|line| line.package_id.starts_with(LOCAL) && !line.manifest_path.starts_with(root));
    if let Some(line) = outside {
        let name = line.target.as_ref().map_or("", |target| &target.name);
        return Err(Refusal::new(
            Its::UnsafePath,
            format!(
                "the package `{name}` is of a folder outside the project, which nothing here \
                 holds, so no program is told; bring it into the project"
            ),
        )
        .into());
    }
    let mut all = Vec::new();
    for line in built().filter(|line| line.manifest_path == root.join("Cargo.toml")) {
        let (Some(path), Some(target)) = (&line.executable, &line.target) else {
            continue;
        };
        if !target.kind.iter().any(|kind| kind == "bin") {
            continue;
        }
        // One outside is another's, and is not opened.
        let is_ours = path.canonicalize().is_ok_and(|path| path.starts_with(root));
        let sha256 = if is_ours { sha256_of(path)? } else { None };
        let Some(sha256) = sha256 else {
            return Err(Fault::new(
                Word::Failed,
                format!(
                    "cargo says it built `{}`, and there is no such file inside the project",
                    target.name
                ),
            ));
        };
        all.push(json!({ "name": target.name, "path": path, "sha256": sha256 }));
    }
    if all.is_empty() {
        Err(Fault::new(
            Word::Failed,
            "cargo ended well, and built no program of the project",
        ))
    } else {
        Ok(all)
    }
}
