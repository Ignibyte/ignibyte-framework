//! Puts a release in its place, whole or not at all.

use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Known;
use ignibyte_project::Place;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::bytes;
use ignibyte_project::place;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;

use crate::files;
use crate::files::There;
use crate::prefix::Prefix;
use crate::release::Release;
use crate::release::build;
use crate::release::paired;
use crate::work::MOST;
use crate::work::PENDING;
use crate::work::Work;
use crate::work::source;

/// The mode of an engine's folder.
const OPEN: u32 = 0o755;

/// Holds the programs `from` to the release `known`, before anything is made.
///
/// # Errors
///
/// `tool-unpinned`, `tool-missing`, `tool-differs` and `usage`.
pub fn hold(known: &Known, from: &[(String, PathBuf)]) -> Result<(), Refusal> {
    let tools = &known.provider.tools;
    // What the release does not say of its programs comes before all else of it.
    paired(known)?;
    let usage = |says: String| Err(Refusal::new(Word::Usage, says));
    if known.provider.lock.at == Place::Provider {
        return usage(format!(
            "`{}` has one lock for all its projects, and such a release is not installed here yet",
            known.provider.engine
        ));
    }
    for (at, (name, _)) in from.iter().enumerate() {
        let is_again = from.iter().take(at).any(|(other, _)| other == name);
        if is_again || !tools.iter().any(|tool| tool.name == *name) {
            return usage(format!(
                "`{}` is given twice, or is no program of the release",
                name.escape_debug()
            ));
        }
    }
    for tool in tools {
        let path = source(from, tool)?;
        let due = build(known, tool)?;
        let is = sha256_of(path)?.ok_or_else(|| {
            Refusal::new(
                Word::ToolMissing,
                format!("{} is not there", path.display()),
            )
        })?;
        if is != due {
            return Err(Refusal::new(
                Word::ToolDiffers,
                format!(
                    "{} is {is}, and the release's `{}` is {due}; give the release's own",
                    path.display(),
                    tool.name
                ),
            ));
        }
    }
    Ok(())
}

/// Installs the release of the file `document` in the folder `prefix`, each program from where
/// `from` has it. Says also whether it was new: one that is there already is left as it is.
///
/// # Errors
///
/// `tool-unpinned`, `tool-missing`, `tool-differs` and `usage` for the programs; `exists` and
/// `unsafe-path` for a place that something else has; `busy`; `provider-differs` for an
/// installed document that was changed; and what reading a document refuses.
pub fn install(
    prefix: &Path,
    document: &Path,
    from: &[(String, PathBuf)],
) -> Result<(Release, bool), Refusal> {
    let known = Known::open(document)?;
    let text = bytes(document, MOST)?.unwrap_or_default();
    if sha256(&text) != known.sha256 {
        return Err(Refusal::new(
            Word::Changed,
            format!(
                "{} changed while it was read; ask again",
                document.display()
            ),
        ));
    }
    hold(&known, from)?;
    let (prefix, _held) = Prefix::make(prefix)?;
    let to = prefix.place(&known);
    let work = Work::of(&prefix, PENDING, &known, &text);
    let engine = prefix.join(&known.provider.engine);
    if files::is_folder(&engine)? && files::there(&to)? != There::Nothing {
        let there = Release::at(&to)?;
        if there.known.sha256 != known.sha256 {
            return Err(Refusal::new(
                Word::Exists,
                format!(
                    "{} is this commit by another document, {}; two builds of one commit are not \
                     kept, so find out which is its owner's",
                    to.display(),
                    there.known.sha256
                ),
            ));
        }
        there.prove()?;
        work.clear()?;
        return Ok((there, false));
    }
    work.clear()?;
    files::folder(&engine, OPEN)?;
    files::sync(&prefix.join("."))?;
    let done = work
        .note()
        .and_then(|()| work.fill(from))
        .and_then(|()| place(&work.folder, &to));
    if done.is_err() {
        work.clear()?;
    }
    done?;
    files::sync(&engine)?;
    // What is left is the note alone.
    work.clear()?;
    Ok((Release::at(&to)?, true))
}
