//! The detector's entry: one walk of the folders only recipes write, held
//! to the files the recipes write.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_recipes::Kind;
use ignibyte_recipes::Written;
use ignibyte_views::layout;

use super::finding::Finding;
use super::finding::Rule;
use crate::error::Error;
use crate::files;

/// The folders the detector judges, relative to the root: the ones in which
/// every file is a recipe's output.
const FOLDERS: [&str; 37] = [
    "actions",
    "blocks",
    "calculators",
    "components",
    "entities",
    "exports",
    "feeds",
    "layouts",
    "pages",
    "parts",
    "product",
    "resources/views/components",
    "resources/views/errors",
    "resources/views/layouts",
    "resources/views/page",
    "resources/views/pages",
    "roles",
    "specs",
    "src/actions",
    "src/blocks",
    "src/calculators",
    "src/checks",
    "src/crud",
    "src/exports",
    "src/feeds",
    "src/forms",
    "src/inbox",
    "src/live",
    "src/jobs",
    "src/lists",
    "src/members",
    "src/dashboards",
    "src/rows",
    "src/notifications",
    "src/roles",
    "src/services",
    "tests/product",
];

/// What in a module's folder the detector judges, relative to it.
const MODULE: [&str; 6] = [
    "Cargo.toml",
    "build.rs",
    "entities",
    "pages",
    "src/crud",
    "src/provider.rs",
];

/// The folder of the layouts, relative to the root.
const LAYOUTS: &str = "resources/views/layouts";

/// The comment markers a header line starts with, one per format the
/// recipes write: Rust and TypeScript, TOML, CSS, and a template.
const MARKERS: [&str; 4] = ["//", "#", "/*", "{#"];

/// What follows a marker on a header line.
const HEADER: &str = " @generated";

/// Judges every file in the folders only recipes write (`FOLDERS`) of the
/// app at `root` against the files the recipes write into it, and the same
/// parts of each module, with its manifest, its build script and its
/// provider. Answers the findings in path order; an empty answer is a pass. A
/// file whose name starts with `.` is not judged, but a folder's is walked.
/// A folder that does not exist has nothing to judge.
///
/// # Errors
///
/// [`Error::Written`] when the written set cannot be found, and
/// [`Error::Read`] when a folder or file cannot be read.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    let written = ignibyte_recipes::written(root).map_err(|cause| Error::Written {
        root: root.to_path_buf(),
        source: cause,
    })?;
    let by_path: BTreeMap<&Path, &Written> = written
        .iter()
        .map(|file| (file.path.as_path(), file))
        .collect();
    let mut folders: Vec<String> = FOLDERS.iter().map(ToString::to_string).collect();
    for module in files::modules(root)? {
        folders.extend(MODULE.iter().map(|part| format!("modules/{module}/{part}")));
    }
    let mut findings = Vec::new();
    for folder in folders {
        for path in walk(root, &folder)? {
            let marked = marked(&root.join(&path))?;
            let rule = match by_path.get(path.as_path()) {
                None if marked => Some(Rule::Marked),
                None => Some(Rule::Unwritten),
                Some(file) if marked && file.kind == Kind::Seam => Some(Rule::Marked),
                Some(_) => None,
            };
            if let Some(rule) = rule {
                findings.push(Finding {
                    path,
                    rule,
                    says: None,
                });
            }
        }
    }
    for path in walk(root, LAYOUTS)? {
        let mistakes = layout::mistakes(&text(&root.join(&path))?);
        findings.extend(mistakes.into_iter().map(|says| Finding {
            path: path.clone(),
            rule: Rule::Regionless,
            says: Some(says),
        }));
    }
    findings.sort();
    Ok(findings)
}

/// The file at `path`, with any invalid UTF-8 replaced.
fn text(path: &Path) -> Result<String, Error> {
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|cause| Error::Read {
            path: path.to_path_buf(),
            source: cause,
        })
}

/// Every file under `<root>/<folder>`, or the file that it is, relative to
/// `root`, but those whose name starts with `.`; none when it does not
/// exist.
fn walk(root: &Path, folder: &str) -> Result<Vec<PathBuf>, Error> {
    let at = root.join(folder);
    match fs::metadata(&at) {
        Ok(found) if found.is_file() => return Ok(vec![PathBuf::from(folder)]),
        Ok(_) => {}
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(cause) => {
            return Err(Error::Read {
                path: at,
                source: cause,
            });
        }
    }
    let mut out = Vec::new();
    for path in files::files(&at)? {
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if !hidden {
            out.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
        }
    }
    Ok(out)
}

/// Whether a line of the file at `path` is a header line: a comment marker,
/// then ` @generated`. The bytes are read as text with any invalid UTF-8
/// replaced, so an image is judged by its path alone.
fn marked(path: &Path) -> Result<bool, Error> {
    let text = text(path)?;
    let mut lines = text.lines().map(str::trim_start);
    Ok(lines.any(|line| {
        MARKERS.iter().any(|marker| {
            line.strip_prefix(marker)
                .is_some_and(|rest| rest.starts_with(HEADER))
        })
    }))
}
