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

/// The folder of the app's Rust.
const SOURCE: &str = "src";

/// The folder of the app's frontend.
const FRONTEND: &str = "resources/js";

/// The folder of Laravel's views.
const VIEWS: &str = "resources/views";

/// The folders at any depth that hold nothing the app wrote: what npm and
/// cargo fetch or build, and what the app serves or stores.
const SKIPPED: [&str; 6] = [
    "node_modules",
    "target",
    "public",
    "storage",
    "bootstrap",
    "vendor",
];

/// Judges every file of the app at `root` and answers the findings in path
/// and line order. An empty answer is a pass. A folder npm or cargo fills
/// (`node_modules`, `target`, `vendor`), one the app serves or stores into
/// (`public`, `storage`, `bootstrap`), and one whose name starts with `.`
/// are not walked.
///
/// # Errors
///
/// [`Error::Read`] when a folder or file cannot be read, and
/// [`Error::Parse`] when a `.rs` file under `src/` does not lex.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    let mut findings = Vec::new();
    for path in tree(root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let extension = path.extension().and_then(|extension| extension.to_str());
        match extension {
            Some("rs") if relative.starts_with(SOURCE) => findings.extend(rust(&path)?),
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

/// Every file under `folder` the detector judges, in path order.
fn tree(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut out = Vec::new();
    for path in files::entries(folder)? {
        if !path.is_dir() {
            out.push(path);
            continue;
        }
        let name = path.file_name().and_then(|name| name.to_str());
        let skipped = name.is_none_or(|name| name.starts_with('.') || SKIPPED.contains(&name));
        if !skipped {
            out.extend(tree(&path)?);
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
