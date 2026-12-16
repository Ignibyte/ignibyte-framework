//! The detector's entry: one walk of the folders only recipes write, held
//! to the files the recipes write.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_recipes::Kind;
use ignibyte_recipes::Written;

use super::finding::Finding;
use super::finding::Rule;
use crate::error::Error;
use crate::files;

/// The folders the detector judges, relative to the root: the ones in which
/// every file is a recipe's output.
const FOLDERS: [&str; 27] = [
    "blocks",
    "components",
    "entities",
    "layouts",
    "pages",
    "parts",
    "product",
    "resources/js/components",
    "resources/js/crud",
    "resources/js/forms",
    "resources/js/layouts",
    "resources/js/lists",
    "resources/js/members",
    "resources/js/pages",
    "roles",
    "specs",
    "src/blocks",
    "src/checks",
    "src/crud",
    "src/forms",
    "src/jobs",
    "src/lists",
    "src/members",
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
const LAYOUTS: &str = "resources/js/layouts";

/// The comment markers a header line starts with, one per format the
/// recipes write: Rust and TypeScript, TOML, and CSS.
const MARKERS: [&str; 3] = ["//", "#", "/*"];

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
                    region: None,
                });
            }
        }
    }
    findings.extend(regionless(root)?);
    findings.sort();
    Ok(findings)
}

/// The regions each layout of the app lacks, or has twice, of those its list
/// requires. A layout is `<name>-layout.tsx`; its list is the file beside it,
/// `<name>-layout.regions.ts`, or `regions.ts` for the app's.
fn regionless(root: &Path) -> Result<Vec<Finding>, Error> {
    let mut out = Vec::new();
    for path in walk(root, LAYOUTS)? {
        let name = path.to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix("-layout.tsx") else {
            continue;
        };
        let list = if stem.ends_with("/app") {
            format!("{LAYOUTS}/regions.ts")
        } else {
            format!("{stem}-layout.regions.ts")
        };
        let (layout, list) = (text(&root.join(&path))?, root.join(list));
        // A list that is gone is the drift check's to name.
        let required = if list.is_file() {
            text(&list)?
        } else {
            String::new()
        };
        for region in required
            .lines()
            .filter_map(|line| line.trim().strip_suffix(": { required: true },"))
        {
            let mark = format!("data-region={{region('{region}')}}");
            if layout.matches(&mark).count() != 1 {
                out.push(Finding {
                    path: path.clone(),
                    rule: Rule::Regionless,
                    region: Some(region.to_owned()),
                });
            }
        }
    }
    Ok(out)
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
