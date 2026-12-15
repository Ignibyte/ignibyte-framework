//! The detector's entry: one walk over an app's tree.

use std::path::Path;
use std::path::PathBuf;

use proc_macro2::TokenStream;

use super::finding::Finding;
use super::finding::Rule;
use super::literal::Strings;
use super::tag;
use crate::error::Error;
use crate::files;

/// The folder of the app's frontend.
const FRONTEND: &str = "resources/js";

/// The folder of Laravel's views.
const VIEWS: &str = "resources/views";

/// The folders at the app's root that hold nothing the app wrote: what it
/// serves, stores and caches, what it fetched, and the drafts of its pages.
const ROOT_SKIPPED: [&str; 5] = ["public", "storage", "bootstrap", "vendor", "vibe"];

/// The folders at any depth, outside a `src/`, that npm and cargo fill.
const SKIPPED: [&str; 2] = ["node_modules", "target"];

/// Judges every file of the app at `root` and answers the findings in path
/// and line order. An empty answer is a pass. A folder npm or cargo fills
/// (`node_modules`, `target`), one at the root the app serves, stores or
/// fetches into (`public`, `storage`, `bootstrap`, `vendor`), the drafts
/// (`vibe`), and one whose
/// name starts with `.` are not walked. Every folder of a `src/` is.
///
/// # Errors
///
/// [`Error::Read`] when a folder or file cannot be read, and
/// [`Error::Parse`] when a `.rs` file of the app's or a module's `src/`
/// does not lex.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    let mut findings = Vec::new();
    for path in tree(root, root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let extension = path.extension().and_then(|extension| extension.to_str());
        match extension {
            Some("rs") if files::is_source(relative) => findings.extend(rust(&path)?),
            Some("tsx" | "jsx") if !relative.starts_with(FRONTEND) => {
                let message = "a TSX file outside resources/js/";
                findings.push(Finding::new(&path, 1, Rule::Tsx, message));
            }
            Some("html" | "htm") if !relative.starts_with(VIEWS) => {
                let message = "an HTML file outside resources/views/";
                findings.push(Finding::new(&path, 1, Rule::Template, message));
            }
            _ => {}
        }
    }
    findings.sort();
    findings.dedup();
    Ok(findings)
}

/// Every file under `folder`, of the app at `root`, the detector judges, in
/// path order.
fn tree(root: &Path, folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut out = Vec::new();
    for path in files::entries(folder)? {
        if !path.is_dir() {
            out.push(path);
            continue;
        }
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let name = path.file_name().and_then(|name| name.to_str());
        let skipped = name.is_none_or(|name| {
            name.starts_with('.')
                || SKIPPED.contains(&name)
                || (folder == root && ROOT_SKIPPED.contains(&name))
        });
        if files::is_source(relative) || !skipped {
            out.extend(tree(root, &path)?);
        }
    }
    Ok(out)
}

/// `tag`, over one `.rs` file.
fn rust(path: &Path) -> Result<Vec<Finding>, Error> {
    let text = files::read(path)?;
    let stream: TokenStream = syn::parse_str(&text).map_err(|cause| Error::Parse {
        path: path.to_path_buf(),
        source: cause,
    })?;
    let strings = Strings::of(stream);
    let tags = strings
        .literals
        .iter()
        .filter(|literal| tag::holds_tag(&literal.value));
    Ok(tags
        .map(|literal| {
            let message = "a string literal holds an HTML tag";
            Finding::new(path, literal.line, Rule::Tag, message)
        })
        .collect())
}
