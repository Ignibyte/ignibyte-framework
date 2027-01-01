//! What a project's own files are, so that what a program did to them can be told.

use std::collections::BTreeMap;
use std::fs;
use std::fs::DirEntry;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;

/// What tools keep in a project, and an app as it runs: none of it is compared, and no link in
/// it may lead out of the project, for that is where they write.
const LEFT: [&str; 5] = [".git", "node_modules", "public/build", "storage", "target"];

/// The folders that change as a build writes in them.
const WRITTEN_IN: [&str; 2] = ["", "public"];

/// One entry of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// What it holds: its kind, its mode, and its bytes by their SHA-256.
    holds: String,
    /// Its number and when it was last changed in any way, which no program sets back.
    touched: Option<(u64, i64, i64)>,
}

/// The entries of a project at one moment.
#[derive(Debug)]
pub(crate) struct Tree(BTreeMap<PathBuf, Entry>);

/// Whether the bytes of `below` are not read: its environment, which has secrets.
fn is_secret(below: &Path) -> bool {
    let name = below.file_name().unwrap_or_default().to_string_lossy();
    name == ".env" || (name.starts_with(".env.") && name != ".env.example")
}

/// The project's own files at `root`, each with what it holds: its mode, and its bytes by their
/// SHA-256. What tools keep there is left out, a secret's bytes are not read, and no link is
/// followed.
///
/// # Errors
///
/// `unreadable`.
pub fn own_files(root: &Path) -> Result<BTreeMap<String, String>, Refusal> {
    let mut tree = Tree(BTreeMap::new());
    tree.walk(root, Path::new(""), Links::Told)?;
    let all = tree.0.into_iter();
    Ok(all
        .map(|(path, one)| (path.display().to_string(), one.holds))
        .collect())
}

/// What becomes of a link that leads out of the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Links {
    /// It is refused, where tools write too.
    Held,
    /// It is told as any other entry.
    Told,
}

impl Tree {
    /// The entries of the project at `root`. No link is followed.
    ///
    /// # Errors
    ///
    /// `unsafe-path` for a link that leads out of the project, through which a program would
    /// write or read what is not held, and `unreadable`.
    pub(crate) fn of(root: &Path) -> Result<Self, Refusal> {
        let mut tree = Self(BTreeMap::new());
        tree.walk(root, Path::new(""), Links::Held)?;
        Ok(tree)
    }

    /// Adds what is in the folder `below` of `root`.
    fn walk(&mut self, root: &Path, below: &Path, links: Links) -> Result<(), Refusal> {
        let folder = root.join(below);
        for entry in fs::read_dir(&folder).map_err(Refusal::io("read", &folder))? {
            let entry = entry.map_err(Refusal::io("read", &folder))?;
            let below = below.join(entry.file_name());
            if LEFT.iter().any(|left| below == Path::new(left)) {
                if links == Links::Held {
                    owned(root, &entry)?;
                }
                continue;
            }
            let path = entry.path();
            let its = fs::symlink_metadata(&path).map_err(Refusal::io("look at", &path))?;
            let holds = if its.is_symlink() {
                if links == Links::Held {
                    inside(root, &path)?;
                }
                let to = fs::read_link(&path).map_err(Refusal::io("read", &path))?;
                format!("link {}", to.display())
            } else if its.is_dir() {
                "folder".to_owned()
            } else if !its.is_file() {
                "other".to_owned()
            } else if is_secret(&below) {
                "unread".to_owned()
            } else {
                sha256_of(&path)?.unwrap_or_default()
            };
            let is_written_in =
                its.is_dir() && WRITTEN_IN.iter().any(|one| below == Path::new(one));
            let one = Entry {
                holds: format!("{:o} {holds}", its.mode()),
                touched: (!is_written_in).then(|| (its.ino(), its.ctime(), its.ctime_nsec())),
            };
            self.0.insert(below.clone(), one);
            if its.is_dir() {
                self.walk(root, &below, links)?;
            }
        }
        Ok(())
    }

    /// Each entry that is not in `after` what it is here, that is gone or that is new.
    pub(crate) fn changed(&self, after: &Self) -> Vec<String> {
        self.differing(after, |one| &one.holds)
    }

    /// The same, and each entry that was only touched: written anew with the bytes it had, say.
    pub(crate) fn touched(&self, after: &Self) -> Vec<String> {
        self.differing(after, |one| one)
    }

    /// Each entry of which `what` is not the same here and in `after`.
    fn differing<'tree, T: PartialEq + ?Sized + 'tree>(
        &'tree self,
        after: &'tree Self,
        what: impl Fn(&'tree Entry) -> &'tree T,
    ) -> Vec<String> {
        let new = after.0.keys().filter(|path| !self.0.contains_key(*path));
        let old = self
            .0
            .iter()
            .filter(|(path, one)| after.0.get(*path).map(&what) != Some(what(one)))
            .map(|(path, _)| path);
        let mut all: Vec<String> = old
            .chain(new)
            .map(|path| path.display().to_string())
            .collect();
        all.sort();
        all
    }

    /// The SHA-256 of all its entries, and of no secret's bytes.
    pub(crate) fn digest(&self) -> String {
        let lines: String = self
            .0
            .iter()
            .map(|(path, one)| format!("{}\0{}\n", path.display(), one.holds))
            .collect();
        sha256(lines.as_bytes())
    }
}

/// Refuses `entry`, and what is in it at any depth, when a link there leads out of `root`.
fn owned(root: &Path, entry: &DirEntry) -> Result<(), Refusal> {
    let path = entry.path();
    let its = match entry.file_type() {
        Ok(its) => its,
        // What tools keep comes and goes.
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(Refusal::io("look at", &path)(error)),
    };
    if its.is_symlink() {
        return inside(root, &path);
    }
    if its.is_dir() {
        for entry in fs::read_dir(&path).map_err(Refusal::io("read", &path))? {
            owned(root, &entry.map_err(Refusal::io("read", &path))?)?;
        }
    }
    Ok(())
}

/// Refuses the link `path` when it leads out of `root`, or nowhere.
fn inside(root: &Path, path: &Path) -> Result<(), Refusal> {
    if fs::canonicalize(path).is_ok_and(|to| to.starts_with(root)) {
        return Ok(());
    }
    Err(Refusal::new(
        Word::UnsafePath,
        format!(
            "{} is a link that leads out of the project, or nowhere; put the file itself there",
            path.display()
        ),
    ))
}
