//! The folder of an installation: the command, its releases, and what was chosen.

use std::env;
use std::fs;
use std::fs::File;
use std::fs::TryLockError;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_pair::files;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::bytes;
use ignibyte_project::sha256;
use ignibyte_project::within;

use crate::choices::Choices;
use crate::choices::MOST;

/// The folder of the command, which is to be first in `PATH`.
pub(crate) const BIN: &str = "bin";

/// The command, in that folder.
pub(crate) const COMMAND: &str = "ignibyte";

/// The file of what was chosen.
pub(crate) const FILE: &str = "platform.json";

/// The folder of the Rust engine's releases, as `ignibyte-pair` keeps them.
const RELEASES: &str = "releases";

/// An installation.
#[derive(Debug, Clone)]
pub struct Home {
    path: PathBuf,
}

/// What was chosen, and the bytes that say it.
#[derive(Debug, Clone)]
pub(crate) struct Said {
    /// What the file says.
    pub(crate) choices: Choices,
    /// Its bytes.
    bytes: Vec<u8>,
}

impl Home {
    /// The installation that this program stands in: its own place says it, and no variable.
    ///
    /// # Errors
    ///
    /// `provider-missing` when it stands in none, and what reading its file refuses.
    pub fn here() -> Result<Self, Refusal> {
        let program = env::current_exe().map_err(Refusal::io("find", Path::new(COMMAND)))?;
        let none = || {
            Refusal::new(
                Word::ProviderMissing,
                format!(
                    "{} stands in no installation; make one with `install --home <folder>`",
                    program.display()
                ),
            )
        };
        let bin = program.parent().ok_or_else(none)?;
        let is_placed = bin.file_name().is_some_and(|name| name == BIN)
            && program.file_name().is_some_and(|name| name == COMMAND);
        let above = bin.parent().filter(|_| is_placed).ok_or_else(none)?;
        let home = Self::at(above);
        home.said()?.ok_or_else(none)?;
        Ok(home)
    }

    /// The installation whose releases are in the folder `releases`, which is the one that this
    /// program stands in: a client was told of both by the same lines.
    ///
    /// # Errors
    ///
    /// `usage` for the releases of another, and what [`Home::here`] refuses.
    pub fn of(releases: &Path) -> Result<Self, Refusal> {
        let home = Self::here()?;
        if releases == home.releases() {
            return Ok(home);
        }
        Err(Refusal::new(
            Word::Usage,
            format!(
                "`{}` is not the folder of the releases of {}; start the client in a shell with \
                 the lines of its `env`",
                releases.display(),
                home.path.display()
            ),
        ))
    }

    /// The installation in the folder `path`, whether it is there yet or not.
    pub(crate) fn at(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
        }
    }

    /// Its folder.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The command in it.
    #[must_use]
    pub fn command(&self) -> PathBuf {
        self.path.join(BIN).join(COMMAND)
    }

    /// The folder of the Rust engine's releases.
    #[must_use]
    pub fn releases(&self) -> PathBuf {
        self.path.join(RELEASES)
    }

    /// What was chosen in it. `None` when there is no such file.
    pub(crate) fn said(&self) -> Result<Option<Said>, Refusal> {
        let Some(bytes) = within(&self.path, FILE, MOST)? else {
            return Ok(None);
        };
        let choices = Choices::read(&bytes, &self.path.join(FILE).display())?;
        Ok(Some(Said { choices, bytes }))
    }

    /// What was chosen in it, which is there.
    ///
    /// # Errors
    ///
    /// `provider-missing`, and what reading the file refuses.
    pub(crate) fn choices(&self) -> Result<Choices, Refusal> {
        self.said()?.map(|said| said.choices).ok_or_else(|| {
            Refusal::new(
                Word::ProviderMissing,
                format!("{} is no installation", self.path.display()),
            )
        })
    }

    /// Holds the folder for one writer until the file is dropped.
    ///
    /// # Errors
    ///
    /// `busy`, and `unreadable`.
    pub(crate) fn hold(&self) -> Result<File, Refusal> {
        let folder = File::open(&self.path).map_err(Refusal::io("open", &self.path))?;
        match folder.try_lock() {
            Ok(()) => Ok(folder),
            Err(TryLockError::WouldBlock) => Err(Refusal::new(
                Word::Busy,
                format!(
                    "another writer holds {}; ask again when it is over",
                    self.path.display()
                ),
            )),
            Err(TryLockError::Error(error)) => Err(Refusal::io("lock", &self.path)(error)),
        }
    }

    /// Puts what `change` makes of the choices in their place, whole, and says whether anything
    /// changed. The folder is held by the caller.
    ///
    /// # Errors
    ///
    /// `changed` when the file is another by then, and `unreadable`.
    pub(crate) fn change(&self, change: impl FnOnce(&mut Choices)) -> Result<bool, Refusal> {
        let path = self.path.join(FILE);
        let said = self.said()?;
        let was = said.ok_or_else(|| changed(&path))?;
        let mut choices = was.choices.clone();
        change(&mut choices);
        if choices == was.choices {
            return Ok(false);
        }
        let text = choices.to_text()?;
        let pending = self
            .path
            .join(format!(".pending.{}", sha256(text.as_bytes())));
        match files::write(&pending, text.as_bytes(), files::PLAIN) {
            // A killed writer left the same bytes, or it is someone's, which is left.
            Err(refusal) if refusal.word() == Word::Exists => {
                if bytes(&pending, MOST)?.as_deref() != Some(text.as_bytes()) {
                    return Err(refusal);
                }
            }
            written => written?,
        }
        if self.said()?.map(|said| said.bytes) != Some(was.bytes) {
            fs::remove_file(&pending).map_err(Refusal::io("remove", &pending))?;
            return Err(changed(&path));
        }
        fs::rename(&pending, &path).map_err(Refusal::io("write", &path))?;
        files::sync(&self.path)?;
        Ok(true)
    }
}

/// The refusal of a file that is another by now.
fn changed(path: &Path) -> Refusal {
    Refusal::new(
        Word::Changed,
        format!(
            "{} changed meanwhile, and is kept; ask again",
            path.display()
        ),
    )
}
