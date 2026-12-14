//! What a command would write, and the writing of it. A recipe's code plans
//! every file first; a refusal comes before the first write, and a dry run
//! or a check takes the same path and stops short of writing.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Serialize;

use crate::catalog::Kind;
use crate::error::Error;

/// The line that opens the lines a recipe owns in a [`Kind::Region`] file,
/// before the region's name.
const REGION_BEGIN: &str = "// @generated:begin ignibyte ";

/// The line that closes them.
const REGION_END: &str = "// @generated:end";

/// What a command does with its plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Write the files.
    Write,
    /// Print what would be written, as lines.
    DryRun,
    /// Print what would be written, as an `ignibyte.writes/1` document.
    DryRunJson,
    /// Write nothing, and fail when anything would be written.
    Check,
}

/// One file a command plans to write.
#[derive(Debug)]
pub(crate) struct Planned {
    /// The path in the app.
    pub(crate) path: String,
    /// Who owns it.
    pub(crate) kind: Kind,
    /// The recipe that writes it.
    pub(crate) recipe: String,
    /// The whole file; for a [`Kind::Region`], the lines between the markers.
    pub(crate) text: String,
    /// A region's name, after `// @generated:begin ignibyte `.
    pub(crate) region: Option<String>,
}

/// The `ignibyte.writes/1` document a dry run prints with `--json`.
#[derive(Debug, Serialize)]
struct Document<'plan> {
    /// `ignibyte.writes/1`.
    schema: &'static str,
    /// Each file the command would create or change.
    writes: Vec<Entry<'plan>>,
}

/// One file of a [`Document`].
#[derive(Debug, Serialize)]
struct Entry<'plan> {
    /// The path in the app.
    path: &'plan str,
    /// Who owns it.
    kind: Kind,
    /// The recipe that writes it.
    recipe: &'plan str,
    /// Whether the file exists already.
    exists: bool,
}

/// Carries out `plan` in the app at `root`, as `mode` says, and returns the
/// lines to print.
///
/// A [`Kind::Generated`] file and a region are written only when they
/// differ; a `once` or `seam` file is written only when it does not exist,
/// and its presence is the caller's to refuse beforehand.
///
/// # Errors
///
/// [`Error::Io`] when a file cannot be read or written, and in
/// [`Mode::Check`], [`Error::Drift`] naming each file that would change.
pub(crate) fn apply(root: &Path, plan: &[Planned], mode: Mode) -> Result<Vec<String>, Error> {
    let mut due = Vec::new();
    for planned in plan {
        let path = root.join(&planned.path);
        let current = read(&path)?;
        let text = match planned.kind {
            Kind::Region => region(planned, current.as_deref().unwrap_or_default()),
            Kind::Generated | Kind::Once | Kind::Seam => planned.text.clone(),
        };
        let fresh = match planned.kind {
            Kind::Generated | Kind::Region => current.as_deref() != Some(text.as_str()),
            Kind::Once | Kind::Seam => current.is_none(),
        };
        if fresh {
            due.push((planned, path, text, current.is_some()));
        }
    }
    match mode {
        Mode::Check => {
            let lines: Vec<String> = due
                .iter()
                .map(|(planned, _, _, exists)| {
                    let state = if *exists { "stale" } else { "missing" };
                    format!("{state} {} (recipe `{}`)", planned.path, planned.recipe)
                })
                .collect();
            if lines.is_empty() {
                Ok(lines)
            } else {
                Err(Error::Drift(lines))
            }
        }
        Mode::DryRunJson => {
            let writes = due
                .iter()
                .map(|(planned, _, _, exists)| Entry {
                    path: &planned.path,
                    kind: planned.kind,
                    recipe: &planned.recipe,
                    exists: *exists,
                })
                .collect();
            let document = Document {
                schema: "ignibyte.writes/1",
                writes,
            };
            serde_json::to_string_pretty(&document)
                .map(|json| vec![json])
                .map_err(|error| Error::Recipe(format!("the dry run's document: {error}")))
        }
        Mode::DryRun => Ok(due
            .iter()
            .map(|(planned, ..)| format!("would write {}", label(planned)))
            .collect()),
        Mode::Write => {
            let mut lines = Vec::new();
            for (planned, path, text, _) in &due {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(Error::io(format!("create {}", parent.display())))?;
                }
                fs::write(path, text).map_err(Error::io(format!("write {}", planned.path)))?;
                lines.push(format!("wrote {}", label(planned)));
            }
            Ok(lines)
        }
    }
}

/// A planned file's path, with its kind when it is not plainly generated.
fn label(planned: &Planned) -> String {
    match planned.kind {
        Kind::Generated => planned.path.clone(),
        Kind::Once => format!("{} (once)", planned.path),
        Kind::Seam => format!("{} (seam)", planned.path),
        Kind::Region => format!("{} (its generated region)", planned.path),
    }
}

/// The file `current` with `planned`'s lines between its markers: replaced
/// when the markers are there, and added at the end, after a blank line,
/// when they are not.
fn region(planned: &Planned, current: &str) -> String {
    let name = planned.region.as_deref().unwrap_or_default();
    let begin = format!("{REGION_BEGIN}{name}");
    let block = format!("{begin}\n{}{REGION_END}\n", planned.text);
    let Some(start) = current.find(&begin) else {
        let gap = match current {
            "" => "",
            text if text.ends_with("\n\n") => "",
            text if text.ends_with('\n') => "\n",
            _ => "\n\n",
        };
        return format!("{current}{gap}{block}");
    };
    let (before, rest) = current.split_at(start);
    let after = rest
        .find(REGION_END)
        .and_then(|end| rest.get(end + REGION_END.len()..))
        .map(|tail| tail.strip_prefix('\n').unwrap_or(tail))
        .unwrap_or_default();
    format!("{before}{block}{after}")
}

/// The text of the file at `path`; none when it does not exist.
///
/// # Errors
///
/// [`Error::Io`] when it exists and cannot be read as UTF-8.
pub(crate) fn read(path: &Path) -> Result<Option<String>, Error> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io(format!("read {}", path.display()))(error)),
    }
}

/// The file stems in the folder `dir` of the files ending in `suffix`, in
/// name order; none when the folder does not exist.
///
/// # Errors
///
/// [`Error::Io`] when the folder cannot be listed.
pub(crate) fn stems(dir: &Path, suffix: &str) -> Result<Vec<String>, Error> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(format!("list {}", dir.display()))(error)),
    };
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Error::io(format!("list {}", dir.display())))?;
        let name = entry.file_name();
        if let Some(stem) = name.to_str().and_then(|name| name.strip_suffix(suffix)) {
            out.push(stem.to_owned());
        }
    }
    out.sort();
    Ok(out)
}
