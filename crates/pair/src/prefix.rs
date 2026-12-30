//! The folder that releases are installed in.

use std::fs::File;
use std::fs::TryLockError;
use std::os::unix::ffi::OsStrExt;
use std::path;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Known;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::bytes;
use ignibyte_project::is_hex;

use crate::files;
use crate::files::There;
use crate::release::Release;

/// The file that says whose folder it is, and that its writers lock.
const MARKER: &str = "ignibyte-releases.json";

/// What it holds.
const SAYS: &str = "{\n  \"schema\": \"ignibyte.releases/1\"\n}\n";

/// The most bytes of it that are read.
const MOST: u64 = 4096;

/// How many digits a commit has.
const COMMIT: usize = 40;

/// The mode of the folder.
const PRIVATE: u32 = 0o700;

/// A folder of releases.
#[derive(Debug, Clone)]
pub struct Prefix {
    path: PathBuf,
}

/// A folder in a release's place that is not to be trusted, and why.
#[derive(Debug)]
pub struct Unsound {
    /// The folder.
    pub path: PathBuf,
    /// Why.
    pub why: Refusal,
}

/// The refusal when another holds `path`.
pub(crate) fn held(error: TryLockError, path: &Path, by: &str) -> Refusal {
    match error {
        TryLockError::WouldBlock => Refusal::new(
            Word::Busy,
            format!("{by} holds {}; ask again when it is over", path.display()),
        ),
        TryLockError::Error(error) => Refusal::io("lock", path)(error),
    }
}

impl Prefix {
    /// The folder of releases `path`, which is there.
    ///
    /// # Errors
    ///
    /// `provider-missing` when nothing is, `exists` when it is another's, `unsafe-path` for a
    /// link, and `unreadable`.
    pub fn open(path: &Path) -> Result<Self, Refusal> {
        let path = path::absolute(path).map_err(Refusal::io("find", path))?;
        if !files::is_folder(&path)? {
            return Err(Refusal::new(
                Word::ProviderMissing,
                format!("{} is not there; install a release in it", path.display()),
            ));
        }
        let marker = path.join(MARKER);
        if bytes(&marker, MOST)?.as_deref() == Some(SAYS.as_bytes()) {
            Ok(Self { path })
        } else {
            Err(files::taken(&path))
        }
    }

    /// The folder of releases `path`, made when it is not there or is empty, and held for one
    /// writer until the file is dropped. A marker that is there is read and never written.
    pub(crate) fn make(path: &Path) -> Result<(Self, File), Refusal> {
        let path = path::absolute(path).map_err(Refusal::io("find", path))?;
        let marker = path.join(MARKER);
        files::folder(&path, PRIVATE)?;
        if files::there(&marker)? == There::Nothing {
            let is_empty = files::names(&path)?.is_empty();
            if is_empty {
                match files::write(&marker, SAYS.as_bytes(), files::PLAIN) {
                    // Another writer was first, and what it wrote is read below.
                    Err(refusal) if refusal.word() == Word::Exists => {}
                    made => made?,
                }
                files::sync(&path)?;
            } else if files::there(&marker)? == There::Nothing {
                return Err(files::taken(&path));
            }
        }
        let its = Self::open(&path)?;
        let lock = its.hold()?;
        Ok((its, lock))
    }

    /// Holds the folder for one writer.
    pub(crate) fn hold(&self) -> Result<File, Refusal> {
        let marker = self.path.join(MARKER);
        let file = files::open(&marker)?.ok_or_else(|| files::taken(&self.path))?;
        file.try_lock()
            .map_err(|error| held(error, &self.path, "another writer"))?;
        Ok(file)
    }

    /// Where `name` is in it.
    pub(crate) fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// Where the release of `known` belongs.
    pub(crate) fn place(&self, known: &Known) -> PathBuf {
        let its = &known.provider;
        self.path.join(&its.engine).join(&its.revision)
    }

    /// The releases in it, by engine and commit, and each folder in the place of one that is not
    /// to be trusted. What else is in it is not looked at, and no link is followed.
    ///
    /// # Errors
    ///
    /// `unreadable`.
    pub fn releases(&self) -> Result<(Vec<Release>, Vec<Unsound>), Refusal> {
        let (mut sound, mut unsound) = (Vec::new(), Vec::new());
        for engine in files::names(&self.path)? {
            let folder = self.path.join(&engine);
            if engine.as_bytes().starts_with(b".") || files::there(&folder)? != There::Folder {
                continue;
            }
            for commit in files::names(&folder)? {
                if !commit.to_str().is_some_and(|commit| is_hex(commit, COMMIT)) {
                    continue;
                }
                let path = folder.join(commit);
                match Release::at(&path) {
                    Ok(release) => sound.push(release),
                    Err(why) => unsound.push(Unsound { path, why }),
                }
            }
        }
        Ok((sound, unsound))
    }
}
