//! What the engine asks git: the commits, what changed between them, what
//! they hold, and the digest of the app's tree.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use rustal_wf::Counting;
use rustal_wf::digest;

use crate::error::Error;

/// The command that makes an app's first commit.
pub(crate) const FIRST: &str = "`git add -A && git commit -m \"Make the app\"`";

/// What `git` prints for `arguments` in the app at `root`, with `index` as
/// its index when one is given.
///
/// # Errors
///
/// [`Error::Refused`] with git's own reason when it fails.
fn asked(root: &Path, arguments: &[&str], index: Option<&Path>) -> Result<String, Error> {
    let mut command = Command::new("git");
    command.args(arguments).current_dir(root);
    // A hook runs with git's own variables, which would name another tree.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let output = command
        .output()
        .map_err(|error| Error::Refused(format!("`git` cannot be run: {error}")))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(Error::Refused(format!(
            "`git {}` failed: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

/// The commit HEAD is; none before the first one.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no repository.
pub(crate) fn commit(root: &Path) -> Result<Option<String>, Error> {
    asked(root, &["rev-parse", "--git-dir"], None)?;
    Ok(asked(
        root,
        &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
        None,
    )
    .ok()
    .map(|text| text.trim().to_owned()))
}

/// The commit HEAD is.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no repository or no commit.
pub(crate) fn head(root: &Path) -> Result<String, Error> {
    commit(root)?.ok_or_else(|| {
        Error::Refused(format!(
            "the app has no commit to begin from; commit it as it is first, with {FIRST}"
        ))
    })
}

/// The app's files that differ from the commit `base`, those git does not
/// hold yet among them, by their paths in the app, in order.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn changed(root: &Path, base: &str) -> Result<Vec<String>, Error> {
    let tracked = asked(
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--relative",
            "-z",
            base,
            "--",
            ".",
        ],
        None,
    )?;
    let new = asked(
        root,
        &[
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            ".",
        ],
        None,
    )?;
    let mut out: Vec<String> = tracked
        .split('\0')
        .chain(new.split('\0'))
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// The folder git keeps the repository in.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no repository.
pub(crate) fn folder(root: &Path) -> Result<PathBuf, Error> {
    asked(root, &["rev-parse", "--absolute-git-dir"], None).map(|path| PathBuf::from(path.trim()))
}

/// The commit `commit` names, or each one after `since` up to it, the oldest
/// first. Of a merge, the line it was merged into is followed.
///
/// # Errors
///
/// [`Error::Refused`] when git has no such commit.
pub(crate) fn commits(
    root: &Path,
    commit: &str,
    since: Option<&str>,
) -> Result<Vec<String>, Error> {
    let whole = |name: &str| {
        asked(
            root,
            &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
            None,
        )
        .map(|text| text.trim().to_owned())
    };
    let last = whole(commit)?;
    let Some(since) = since else {
        return Ok(vec![last]);
    };
    let range = format!("{}..{last}", whole(since)?);
    let listed = asked(
        root,
        &["rev-list", "--first-parent", "--reverse", &range],
        None,
    )?;
    Ok(listed.lines().map(str::to_owned).collect())
}

/// The commit before `commit`; none before the first one.
///
/// # Errors
///
/// [`Error::Refused`] when the history is cut short there, as a shallow
/// clone's is: what came before is then not known.
pub(crate) fn parent(root: &Path, commit: &str) -> Result<Option<String>, Error> {
    // The commit's own text names its parents, where a cut history has none.
    let text = asked(root, &["cat-file", "commit", commit], None)?;
    let Some(parent) = text
        .lines()
        .take_while(|line| !line.is_empty())
        .find_map(|line| line.strip_prefix("parent "))
    else {
        return Ok(None);
    };
    asked(root, &["cat-file", "-e", parent], None).map_err(|_| {
        Error::Refused("its history is cut short; fetch the whole of it".to_owned())
    })?;
    Ok(Some(parent.to_owned()))
}

/// The app's files that differ between the commits `from` and `to`.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn between(root: &Path, from: &str, to: &str) -> Result<Vec<String>, Error> {
    let listed = asked(
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "--relative",
            "-z",
            from,
            to,
            "--",
            ".",
        ],
        None,
    )?;
    Ok(named(&listed))
}

/// The files the commit `commit` holds in the app's `folders`.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn files(root: &Path, commit: &str, folders: &[&str]) -> Result<Vec<String>, Error> {
    let mut arguments = vec!["ls-tree", "-r", "--name-only", "-z", commit, "--"];
    arguments.extend(folders);
    Ok(named(&asked(root, &arguments, None)?))
}

/// The text of the app's file `path` in the commit `commit`.
///
/// # Errors
///
/// [`Error::Refused`] when the commit has no such file.
pub(crate) fn text(root: &Path, commit: &str, path: &str) -> Result<String, Error> {
    asked(
        root,
        &["cat-file", "blob", &format!("{commit}:./{path}")],
        None,
    )
}

/// Writes the files the commit `commit` holds in the app's `folders` into
/// the folder `to`, by their paths in the app.
///
/// # Errors
///
/// [`Error::Refused`] when git fails, and [`Error::Io`] when a file cannot
/// be written.
pub(crate) fn copy(root: &Path, commit: &str, folders: &[&str], to: &Path) -> Result<(), Error> {
    for path in files(root, commit, folders)? {
        let file = to.join(&path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)
                .map_err(Error::io(format!("create {}", parent.display())))?;
        }
        fs::write(&file, text(root, commit, &path)?)
            .map_err(Error::io(format!("write {}", file.display())))?;
    }
    Ok(())
}

/// The paths in `listed`, which git ends each with a zero byte.
fn named(listed: &str) -> Vec<String> {
    listed
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The files of the app as git lists a tree, whichever of them a rule counts.
#[derive(Debug)]
pub(crate) struct Listing {
    /// Each file's path in the app, with its `<mode> <object>`.
    files: Vec<(String, String)>,
}

impl Listing {
    /// The entries of `listed`, each `<meta>\t<path>`, where `held` reads
    /// `<mode> <object>` out of a meta.
    fn new(listed: &str, held: impl Fn(&str) -> Option<String>) -> Self {
        let files = listed
            .split('\0')
            .filter_map(|entry| entry.split_once('\t'))
            .filter_map(|(meta, path)| Some((path.to_owned(), held(meta)?)))
            .collect();
        Self { files }
    }

    /// The digest of the files `counting` counts, each with its mode and what
    /// it holds.
    pub(crate) fn digest(&self, counting: Counting) -> String {
        let mut lines: Vec<String> = self
            .files
            .iter()
            .filter(|(path, _)| counting.counts(path))
            .map(|(path, held)| format!("{path}\0{held}\n"))
            .collect();
        lines.sort();
        digest(&lines.concat())
    }
}

/// The app's files as they are on disk: each one git would keep.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn listing(root: &Path) -> Result<Listing, Error> {
    let index = folder(root)?.join(format!("ignibyte-index-{}", std::process::id()));
    // The app's own index is never touched.
    let listed = asked(root, &["add", "--all", "--", "."], Some(&index)).and_then(|_| {
        asked(
            root,
            &["ls-files", "--stage", "-z", "--", "."],
            Some(&index),
        )
    });
    let _ = fs::remove_file(&index);
    Ok(Listing::new(&listed?, |meta| {
        // `<mode> <object> <stage>`
        meta.rsplit_once(' ').map(|(held, _)| held.to_owned())
    }))
}

/// The app's files in `commit`: the same as [`listing`]'s for the same files.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn listing_of(root: &Path, commit: &str) -> Result<Listing, Error> {
    let listed = asked(root, &["ls-tree", "-r", "-z", commit, "--", "."], None)?;
    Ok(Listing::new(&listed, |meta| {
        // `<mode> <type> <object>`
        let (mode, rest) = meta.split_once(' ')?;
        Some(format!("{mode} {}", rest.split_once(' ')?.1))
    }))
}

/// The digest of the app's tree as it is on disk, by today's rule: what a
/// record is given.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn tree(root: &Path) -> Result<String, Error> {
    Ok(listing(root)?.digest(Counting::Now))
}
