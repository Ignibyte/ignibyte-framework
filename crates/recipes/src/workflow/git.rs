//! What the engine asks git: the commit, what changed since it, and the
//! digest of the app's tree.

use std::fs;
use std::path::Path;
use std::process::Command;

use rustal_wf::Area;
use rustal_wf::digest;

use crate::error::Error;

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
        Error::Refused("the app has no commit to begin from; commit it as it is first".to_owned())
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

/// The digest of the app's tree as it is on disk: each file git would keep
/// and [`Area::counted`] counts, with its mode and what it holds.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn tree(root: &Path) -> Result<String, Error> {
    let folder = asked(root, &["rev-parse", "--absolute-git-dir"], None)?;
    let index = Path::new(folder.trim()).join(format!("ignibyte-index-{}", std::process::id()));
    // The app's own index is never touched.
    let listed = asked(root, &["add", "--all", "--", "."], Some(&index)).and_then(|_| {
        asked(
            root,
            &["ls-files", "--stage", "-z", "--", "."],
            Some(&index),
        )
    });
    let _ = fs::remove_file(&index);
    Ok(digested(&listed?, |meta| {
        // `<mode> <object> <stage>`
        meta.rsplit_once(' ').map(|(held, _)| held.to_owned())
    }))
}

/// The digest of the app's tree in `commit`: the same as [`tree`]'s for the
/// same files.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn tree_of(root: &Path, commit: &str) -> Result<String, Error> {
    let listed = asked(root, &["ls-tree", "-r", "-z", commit, "--", "."], None)?;
    Ok(digested(&listed, |meta| {
        // `<mode> <type> <object>`
        let (mode, rest) = meta.split_once(' ')?;
        Some(format!("{mode} {}", rest.split_once(' ')?.1))
    }))
}

/// The digest of `listed`, git's entries of a tree, each `<meta>\t<path>`,
/// where `held` reads `<mode> <object>` out of a meta.
fn digested(listed: &str, held: impl Fn(&str) -> Option<String>) -> String {
    let mut lines: Vec<String> = listed
        .split('\0')
        .filter_map(|entry| entry.split_once('\t'))
        .filter(|(_, path)| Area::of(path).counted())
        .filter_map(|(meta, path)| Some(format!("{path}\0{}\n", held(meta)?)))
        .collect();
    lines.sort();
    digest(&lines.concat())
}
