//! Work on a release that is not in its place: put beside it to be installed, or taken out of
//! it to be removed. A writer that is killed leaves it, and the next one for that release takes
//! it up.
//!
//! A name proves nothing here. All that is there is looked at first, and only when each entry
//! is shown by its bytes to be the release's own is any of it deleted.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Known;
use ignibyte_project::Refusal;
use ignibyte_project::Tool;
use ignibyte_project::Word;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;

use crate::files;
use crate::files::There;
use crate::prefix::Prefix;
use crate::release::DOCUMENT;
use crate::release::PROGRAMS;
use crate::release::Release;
use crate::release::build;
use crate::release::own;

/// Where a release is put together.
pub(crate) const PENDING: &str = ".pending";

/// Where one is taken apart.
pub(crate) const REMOVING: &str = ".removing";

/// The most bytes a release's document has.
pub(crate) const MOST: u64 = 1024 * 1024;

/// The mode of the folders.
const OPEN: u32 = 0o755;

/// The work on one release: its document beside its folder, there from before the folder is
/// until after it is gone.
pub(crate) struct Work<'known> {
    area: PathBuf,
    note: PathBuf,
    pub(crate) folder: PathBuf,
    known: &'known Known,
    text: &'known [u8],
}

impl<'known> Work<'known> {
    /// The work in `area` on the release of `known`, whose document is `text`.
    pub(crate) fn of(
        prefix: &Prefix,
        area: &str,
        known: &'known Known,
        text: &'known [u8],
    ) -> Self {
        let area = prefix.join(area);
        Self {
            note: area.join(format!("{}{DOCUMENT}", known.sha256)),
            folder: area.join(&known.sha256),
            area,
            known,
            text,
        }
    }

    /// Writes down whose the work is.
    pub(crate) fn note(&self) -> Result<(), Refusal> {
        files::folder(&self.area, OPEN)?;
        files::write(&self.note, self.text, files::PLAIN)?;
        files::sync(&self.area)
    }

    /// Puts the release together, each program copied from where `from` has it, and proves it
    /// where it lies.
    pub(crate) fn fill(&self, from: &[(String, PathBuf)]) -> Result<(), Refusal> {
        let its = Release {
            known: self.known.clone(),
            path: self.folder.clone(),
        };
        files::folder(&self.folder, OPEN)?;
        let programs = self.folder.join(PROGRAMS);
        files::folder(&programs, OPEN)?;
        files::write(&its.document(), self.text, files::PLAIN)?;
        for tool in &self.known.provider.tools {
            let path = source(from, tool)?;
            let program = files::read(path)?.unwrap_or_default();
            // What is written is what was held to the release, and not what is there later.
            if sha256(&program) != build(self.known, tool)? {
                return Err(Refusal::new(
                    Word::ToolDiffers,
                    format!(
                        "{} changed meanwhile; nothing was installed",
                        path.display()
                    ),
                ));
            }
            files::write(&programs.join(&tool.name), &program, files::PROGRAM)?;
        }
        files::sync(&programs)?;
        files::sync(&self.folder)?;
        its.prove()
    }

    /// Everything there, in the order it is to be deleted in, once each entry is proven to be
    /// the release's.
    fn proven(&self) -> Result<Vec<PathBuf>, Refusal> {
        if !files::is_folder(&self.area)? {
            return Ok(Vec::new());
        }
        let has_folder = files::is_folder(&self.folder)?;
        match sha256_of(&self.note)? {
            None if has_folder => return Err(files::taken(&self.folder)),
            None => return Ok(Vec::new()),
            Some(is) if is != self.known.sha256 => return Err(files::taken(&self.note)),
            Some(_) => files::alone(&self.note)?,
        }
        let mut all = if has_folder {
            own(self.known, &self.folder)?
        } else {
            Vec::new()
        };
        all.push(self.note.clone());
        Ok(all)
    }

    /// Deletes what is there, or refuses and deletes nothing. Says whether anything was there.
    pub(crate) fn clear(&self) -> Result<bool, Refusal> {
        let all = self.proven()?;
        for path in &all {
            // A folder goes only when it is empty, so what came meanwhile stays.
            let gone = match files::there(path)? {
                There::Folder => fs::remove_dir(path),
                There::File => fs::remove_file(path),
                There::Nothing | There::Link => return Err(files::taken(path)),
            };
            gone.map_err(Refusal::io("remove", path))?;
        }
        if !all.is_empty() {
            files::sync(&self.area)?;
        }
        Ok(!all.is_empty())
    }
}

/// The file that `from` has for `tool`.
///
/// # Errors
///
/// `tool-missing`, when it has none.
pub(crate) fn source<'from>(
    from: &'from [(String, PathBuf)],
    tool: &Tool,
) -> Result<&'from Path, Refusal> {
    from.iter()
        .find(|(name, _)| *name == tool.name)
        .map(|(_, path)| path.as_path())
        .ok_or_else(|| {
            Refusal::new(
                Word::ToolMissing,
                format!(
                    "the release has `{0}`, which was not given; add `--tool {0}=<file>`",
                    tool.name
                ),
            )
        })
}
