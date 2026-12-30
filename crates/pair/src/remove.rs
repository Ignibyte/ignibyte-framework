//! Takes one release away, and nothing else.

use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Known;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::bytes;
use ignibyte_project::place;
use ignibyte_project::sha256;

use crate::files;
use crate::prefix::Prefix;
use crate::prefix::held;
use crate::release::own;
use crate::release::told;
use crate::resolve::pick;
use crate::work::MOST;
use crate::work::REMOVING;
use crate::work::Work;

/// Ends the removals of the release that a killed call began. Says whether there was one.
fn finish(prefix: &Prefix, revision: &str, engine: Option<&str>) -> Result<bool, Refusal> {
    let area = prefix.join(REMOVING);
    if !files::is_folder(&area)? {
        return Ok(false);
    }
    let mut is_any = false;
    for name in files::names(&area)? {
        let Some(sha) = name.to_str().and_then(told) else {
            continue;
        };
        let path = area.join(&name);
        let text = bytes(&path, MOST)?.unwrap_or_default();
        // One that is not what its name tells is nobody's to act on.
        if sha256(&text) != sha {
            continue;
        }
        let known = Known::open(&path)?;
        let its = &known.provider;
        if its.revision == revision && engine.is_none_or(|engine| engine == its.engine) {
            is_any |= Work::of(prefix, REMOVING, &known, &text).clear()?;
        }
    }
    Ok(is_any)
}

/// Removes the release `revision`, of `engine` when it is said, from the folder `prefix`.
/// Gives where it was, or `None` when a killed call had begun it and this ended it.
///
/// # Errors
///
/// `provider-missing` when it is not there; `busy` while a program of it runs or another writes;
/// `exists`, `tool-differs` and `unsafe-path` when anything in it did not come with it, and then
/// all of it stays; `provider-differs`, `usage` and `unreadable`.
pub fn remove(
    prefix: &Path,
    revision: &str,
    engine: Option<&str>,
) -> Result<Option<PathBuf>, Refusal> {
    let prefix = Prefix::open(prefix)?;
    let _held = prefix.hold()?;
    let is_finished = finish(&prefix, revision, engine)?;
    let (sound, unsound) = prefix.releases()?;
    let its = match pick(sound, unsound, revision, engine) {
        Err(refusal) if is_finished && refusal.word() == Word::ProviderMissing => return Ok(None),
        its => its?,
    };
    let document = its.document();
    let used = files::open(&document)?.ok_or_else(|| files::taken(&its.path))?;
    used.try_lock()
        .map_err(|error| held(error, &its.path, "a program of the release"))?;
    own(&its.known, &its.path)?;
    let text = bytes(&document, MOST)?.unwrap_or_default();
    let work = Work::of(&prefix, REMOVING, &its.known, &text);
    work.clear()?;
    work.note()?;
    if let Err(refusal) = place(&its.path, &work.folder) {
        work.clear()?;
        return Err(refusal);
    }
    work.clear()?;
    Ok(Some(its.path))
}
