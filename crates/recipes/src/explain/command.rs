//! The commands of `ignibyte wiki`.

use std::fs;
use std::path::Path;

use crate::engine;
use crate::error::Error;
use crate::explain::judge::Owed;
use crate::explain::page;
use crate::explain::state::State;
use crate::explain::verdict;
use crate::explain::verdict::Depth;
use crate::explain::words;

/// `ignibyte wiki check`.
///
/// # Errors
///
/// [`Error::Refused`] saying each thing that is owed, and what git, the specs
/// and the records return.
pub(crate) fn check(root: &Path) -> Result<Vec<String>, Error> {
    let verdict = verdict::verdict(root, Depth::Whole)?;
    let lines = verdict.lines();
    if lines.is_empty() {
        return Ok(vec![format!(
            "{} on {} current; {} in no section",
            words::counted(verdict.sections, "section"),
            words::counted(verdict.pages, "page"),
            words::counted(verdict.left, "file")
        )]);
    }
    Err(Error::Refused(format!(
        "the pages of `docs/` are owed {}:\n  {}",
        words::counted(verdict.owed.len(), "update"),
        lines.join("\n  ")
    )))
}

/// `ignibyte wiki record <page>...`: writes the hash of each file beside its
/// path, in each page of `pages` whose words are of what its files hold now.
///
/// # Errors
///
/// [`Error::Refused`], and nothing is written, when a page is none, has a
/// fault, or has a section whose words are of other bytes.
pub(crate) fn record(root: &Path, pages: &[String]) -> Result<Vec<String>, Error> {
    let state = State::new(root)?;
    let moments = state.moments();
    let owed = state.case(&moments).owed();
    let generated = state.generated(root)?;
    let mut due = Vec::new();
    let mut written = Vec::new();
    let mut out = Vec::new();
    for path in pages {
        let path = path.strip_prefix("./").unwrap_or(path);
        let Some(page) = state.now.pages.iter().find(|page| page.path == path) else {
            return Err(Error::Refused(format!(
                "`{path}` is no page of `docs/` that git holds or could"
            )));
        };
        due.extend(
            owed.iter()
                .filter(|one| one.asks_for_words())
                .chain(&generated)
                .filter(|one| one.page.as_deref() == Some(path))
                .flat_map(Owed::lines),
        );
        let mut hashes = Vec::new();
        for section in &page.sections {
            for source in &section.sources {
                if let Some(hash) = state.now.files.get(&source.path) {
                    hashes.push((source, hash.as_str()));
                }
            }
            out.push(format!(
                "recorded {}: {}",
                section.place(),
                words::counted(section.sources.len(), "file")
            ));
        }
        if page.sections.is_empty() && due.is_empty() {
            return Err(Error::Refused(format!(
                "`{path}` has no section that names a file; put `<!-- explains`, each file on \
                 a line of its own and `-->` right under a heading"
            )));
        }
        let text = engine::read(&root.join(path))?.unwrap_or_default();
        written.push((path, page::recorded(&text, &hashes), text));
    }
    if !due.is_empty() {
        return Err(Error::Refused(format!(
            "nothing is recorded, for a hash is no update:\n  {}",
            due.join("\n  ")
        )));
    }
    for (path, text, before) in written {
        if text != before {
            fs::write(root.join(path), text).map_err(Error::io(format!("write {path}")))?;
        }
    }
    Ok(out)
}
