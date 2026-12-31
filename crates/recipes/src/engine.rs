//! What a command would write, and the writing of it. A recipe's code plans
//! every file first; a refusal comes before the first write, and a dry run
//! or a check takes the same path and stops short of writing.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::catalog::Kind;
use crate::error::Error;
use crate::written;

/// What opens the lines a recipe owns in a [`Kind::Region`] file, in a comment,
/// before the region's name.
const REGION_BEGIN: &str = "@generated:begin ignibyte ";

/// What closes them.
const REGION_END: &str = "@generated:end";

/// What begins and ends a comment of a line in the file at `path`.
fn comment(path: &str) -> (&'static str, &'static str) {
    if Path::new(path).extension().is_some_and(|kind| kind == "md") {
        ("<!-- ", " -->")
    } else {
        ("// ", "")
    }
}

/// The line, with its end, that opens the region `name` of the file at `path`.
fn opening(path: &str, name: &str) -> String {
    let (begin, end) = comment(path);
    format!("{begin}{REGION_BEGIN}{name}{end}\n")
}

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
#[derive(Clone, Debug)]
pub(crate) struct Planned {
    /// The path in the app.
    pub(crate) path: String,
    /// Who owns it.
    pub(crate) kind: Kind,
    /// The recipe that writes it.
    pub(crate) recipe: String,
    /// The whole file; for a [`Kind::Region`], the lines between the
    /// markers; for a [`Kind::Wire`], the line.
    pub(crate) text: String,
    /// A region's name, after `@generated:begin ignibyte `.
    pub(crate) region: Option<String>,
    /// Where a wire's line goes when the file lacks it.
    pub(crate) anchor: Option<Anchor>,
}

impl Planned {
    /// The lines that open and close its region; none when it is no region.
    pub(crate) fn markers(&self) -> Option<(String, String)> {
        let name = self.region.as_deref()?;
        let (begin, end) = comment(&self.path);
        Some((
            opening(&self.path, name).trim_end().to_owned(),
            format!("{begin}{REGION_END}{end}"),
        ))
    }
}

/// The line of a file that a wire is put beside.
#[derive(Clone, Debug)]
pub(crate) struct Anchor {
    /// Text the line holds.
    pub(crate) holds: String,
    /// Whether the wire goes after the line; before it otherwise.
    pub(crate) after: bool,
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
/// and its presence is the caller's to refuse beforehand; a wire is written
/// only when the file lacks its line. Two parts of one file, a region and a
/// wire say, are written together.
///
/// # Errors
///
/// [`Error::Io`] when a file cannot be read or written; [`Error::Refused`],
/// before any write, when a generated file's place holds one that is not a
/// recipe's ([`is_unowned`]), a region has lost its last line, or a wire's file
/// or its anchor line is missing; and
/// in [`Mode::Check`], [`Error::Drift`] naming each file that would change.
pub(crate) fn apply(root: &Path, plan: &[Planned], mode: Mode) -> Result<Vec<String>, Error> {
    let mut due = Vec::new();
    let mut unowned = Vec::new();
    // The text each file will have, so a second part of one file builds on
    // the first.
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for planned in plan {
        let path = root.join(&planned.path);
        let on_disk = read(&path)?;
        if is_unowned(planned, on_disk.as_deref()) {
            unowned.push(unowned_by(&planned.path, &planned.recipe));
            continue;
        }
        let current = texts
            .get(planned.path.as_str())
            .cloned()
            .or_else(|| on_disk.clone());
        let text = match planned.kind {
            Kind::Region => Some(
                region(planned, current.as_deref().unwrap_or_default()).map_err(Error::Refused)?,
            ),
            Kind::Generated if current.as_deref() == Some(planned.text.as_str()) => None,
            Kind::Once | Kind::Seam if current.is_some() => None,
            Kind::Generated | Kind::Once | Kind::Seam => Some(planned.text.clone()),
            Kind::Wire => match wire(planned, current.as_deref()) {
                Ok(text) => text,
                // A check names the wire as gone; any other mode refuses.
                Err(_) if mode == Mode::Check => {
                    due.push((planned, path, on_disk.is_some()));
                    continue;
                }
                Err(reason) => return Err(Error::Refused(reason)),
            },
        };
        let Some(text) = text.filter(|text| current.as_deref() != Some(text.as_str())) else {
            continue;
        };
        texts.insert(&planned.path, text);
        due.push((planned, path, on_disk.is_some()));
    }
    // A page's file may be planned by two recipes, and is named once.
    unowned.sort();
    unowned.dedup();
    if mode != Mode::Check && !unowned.is_empty() {
        return Err(Error::Refused(unowned.join("\n")));
    }
    match mode {
        Mode::Check => {
            let lines: Vec<String> = due
                .iter()
                .map(|(planned, _, exists)| match planned.kind {
                    Kind::Wire => format!(
                        "unwired {}: it lacks `{}` (recipe `{}`)",
                        planned.path,
                        planned.text.trim(),
                        planned.recipe
                    ),
                    _ if *exists => format!("stale {} (recipe `{}`)", planned.path, planned.recipe),
                    _ => format!("missing {} (recipe `{}`)", planned.path, planned.recipe),
                })
                .chain(unowned)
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
                .map(|(planned, _, exists)| Entry {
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
            .map(|(planned, ..)| format!("would {}", label(planned, "write", "wire")))
            .collect()),
        Mode::Write => {
            write(root, &texts)?;
            Ok(due
                .iter()
                .map(|(planned, ..)| label(planned, "wrote", "wired"))
                .collect())
        }
    }
}

/// Why the file at `path`, which `recipe` writes and which begins with no recipe's
/// `@generated` line, is not written over, and what to do about it.
pub(crate) fn unowned_by(path: &str, recipe: &str) -> String {
    format!(
        "unowned {path}: it begins with no recipe's `@generated` line, and the recipe \
         `{recipe}` writes that file\n    never generated here before: it is your own, so \
         move it elsewhere, and run this again\n    generated here before, and damaged: keep \
         a copy of it, restore the whole file from the project's last commit or a copy you \
         have checked, and then run `ignibyte regenerate`; do not move it away first, for \
         what it stands for would go with it"
    )
}

/// Whether the file at `planned`'s place, `on_disk`, is no recipe's to write over:
/// the recipe's own text begins with a recipe's `@generated` line and that file does
/// not. A file that can hold no such line, a JSON document say, is told by nothing.
fn is_unowned(planned: &Planned, on_disk: Option<&str>) -> bool {
    planned.kind == Kind::Generated
        && written::is_generated(&planned.text)
        && on_disk.is_some_and(|text| !written::is_generated(text))
}

/// Writes each of `texts`, by its path in the app. Every file is written
/// beside its place first and moved there after the last one is, so a full
/// disk or a folder that cannot be written leaves the app as it was.
fn write(root: &Path, texts: &BTreeMap<&str, String>) -> Result<(), Error> {
    let mut beside = Vec::new();
    let mut written = Ok(());
    for (name, text) in texts {
        let path = root.join(name);
        let mut new = path.clone().into_os_string();
        new.push(".ignibyte-new");
        let new = PathBuf::from(new);
        written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&new, text))
            .map_err(Error::io(format!("write {name}")));
        beside.push((new, path, name));
        if written.is_err() {
            break;
        }
    }
    if written.is_err() {
        for (new, ..) in beside {
            // The reason for the refusal is the one above; a file that was
            // never made is not there to remove.
            let _ = fs::remove_file(new);
        }
        return written;
    }
    for (new, path, name) in beside {
        fs::rename(new, path).map_err(Error::io(format!("write {name}")))?;
    }
    Ok(())
}

/// A planned file's line: `wrote` or `wired`, its path, and its kind when
/// it is not plainly generated.
fn label(planned: &Planned, wrote: &str, wired: &str) -> String {
    let path = &planned.path;
    match planned.kind {
        Kind::Generated => format!("{wrote} {path}"),
        Kind::Once => format!("{wrote} {path} (once)"),
        Kind::Seam => format!("{wrote} {path} (seam)"),
        Kind::Region => format!("{wrote} {path} (its generated region)"),
        Kind::Wire => format!("{wired} {path}: `{}`", planned.text.trim()),
    }
}

/// The file `current` with `planned`'s line beside its anchor; none when the
/// file holds the line already, wherever the app moved it.
///
/// # Errors
///
/// The reason, when the file or its anchor line is missing.
fn wire(planned: &Planned, current: Option<&str>) -> Result<Option<String>, String> {
    let path = &planned.path;
    let line = planned.text.trim_end_matches('\n');
    let Some(current) = current else {
        return Err(format!(
            "`{path}` does not exist, and the recipe `{}` needs the line `{}` in it",
            planned.recipe,
            line.trim()
        ));
    };
    if current.lines().any(|held| held.trim() == line.trim()) {
        return Ok(None);
    }
    let anchor = planned.anchor.as_ref();
    let holds = anchor
        .map(|anchor| anchor.holds.as_str())
        .unwrap_or_default();
    let after = anchor.is_some_and(|anchor| anchor.after);
    let lines: Vec<&str> = current.lines().collect();
    let Some(at) = lines
        .iter()
        .position(|held| !holds.is_empty() && held.contains(holds))
    else {
        return Err(format!(
            "`{path}` has no line holding `{holds}`, which the recipe `{}` puts `{}` {}; \
             restore that line, or add the recipe's by hand",
            planned.recipe,
            line.trim(),
            if after { "after" } else { "before" }
        ));
    };
    let at = declared(line).map_or(if after { at + 1 } else { at }, |name| {
        sorted(&lines, at, name)
    });
    let mut out = String::with_capacity(current.len() + line.len() + 1);
    for held in lines
        .iter()
        .take(at)
        .chain([&line])
        .chain(lines.iter().skip(at))
    {
        out.push_str(held);
        out.push('\n');
    }
    Ok(Some(out))
}

/// The module that `line` declares and nothing else; none when it declares
/// none.
fn declared(line: &str) -> Option<&str> {
    let line = line.strip_prefix("pub ").unwrap_or(line);
    line.strip_prefix("mod ")?.strip_suffix(';')
}

/// Whether `line` is an attribute, which goes with the declaration after it.
fn is_attribute(line: &str) -> bool {
    line.trim_start().starts_with("#[")
}

/// Where in `lines` the module `name` is declared, as rustfmt orders them:
/// among the declarations that stand together with the one at `anchor`, each
/// with the attributes before it (`#[path = …]`).
fn sorted(lines: &[&str], anchor: usize, name: &str) -> usize {
    let own = |line: &&str| declared(line).is_some() || is_attribute(line);
    let first = anchor
        - lines
            .iter()
            .take(anchor)
            .rev()
            .take_while(|line| own(line))
            .count();
    let mut at = first;
    loop {
        let attributes = lines
            .iter()
            .skip(at)
            .take_while(|line| is_attribute(line))
            .count();
        let held = lines.get(at + attributes).and_then(|line| declared(line));
        match held {
            Some(held) if held < name => at += attributes + 1,
            _ => return at,
        }
    }
}

/// The file `current` with `planned`'s lines between its markers: replaced
/// when the markers are there, and added at the end, after a blank line,
/// when they are not.
///
/// # Errors
///
/// The reason, when the file has the first marker and not the last: what
/// follows may be the app's.
pub(crate) fn region(planned: &Planned, current: &str) -> Result<String, String> {
    let name = planned.region.as_deref().unwrap_or_default();
    let begin = opening(&planned.path, name);
    let (opens, closes) = comment(&planned.path);
    let last = format!("{opens}{REGION_END}{closes}");
    let block = format!("{begin}{}{last}\n", planned.text);
    let Some(start) = current.find(&begin) else {
        let gap = match current {
            "" => "",
            text if text.ends_with("\n\n") => "",
            text if text.ends_with('\n') => "\n",
            _ => "\n\n",
        };
        return Ok(format!("{current}{gap}{block}"));
    };
    let (before, rest) = current.split_at(start);
    let held = rest.strip_prefix(&begin).unwrap_or(rest);
    let (_, after) = held
        .split_once(&last)
        .filter(|(own, _)| !own.contains(REGION_BEGIN))
        .ok_or_else(|| {
            format!(
                "`{}` has the line `{}` and no `{last}` after it; put that line back where \
                 the recipe's lines end",
                planned.path,
                begin.trim_end()
            )
        })?;
    let after = after.strip_prefix('\n').unwrap_or(after);
    Ok(format!("{before}{block}{after}"))
}

/// Whether the app at `root` still holds `planned`: its generated file, or
/// its region's opening line.
///
/// # Errors
///
/// [`Error::Io`] when the file cannot be read.
pub(crate) fn holds(root: &Path, planned: &Planned) -> Result<bool, Error> {
    let text = read(&root.join(&planned.path))?;
    Ok(match &planned.region {
        Some(name) => text.is_some_and(|text| text.contains(&opening(&planned.path, name))),
        None => planned.kind == Kind::Generated && text.is_some(),
    })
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

/// Every file under the folder `dir`, by its path from it with `/` between, in
/// order; none when the folder does not exist.
///
/// # Errors
///
/// [`Error::Io`] when a folder cannot be listed.
pub(crate) fn within(dir: &Path) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let mut left = vec![String::new()];
    while let Some(inside) = left.pop() {
        for name in stems(&dir.join(&inside), "")? {
            let path = format!("{inside}{name}");
            if dir.join(&path).is_dir() {
                left.push(format!("{path}/"));
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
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
