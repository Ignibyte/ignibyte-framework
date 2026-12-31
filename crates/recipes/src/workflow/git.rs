//! What the engine asks git: the commits, what changed between them, what
//! they hold, and the digest of the app's tree.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use rustal_wf::Area;
use rustal_wf::Counting;
use rustal_wf::GAPS;

use crate::error::Error;

/// How many files are asked of one git: a pipe holds 64 KiB, and a hash is at
/// most 65 bytes with its line's end.
const AT_ONCE: usize = 500;

/// The folder of what `ignibyte` writes for itself, in the app. Git's own folder
/// may be closed to an agent, which must still say what it changed.
const SCRATCH: &str = "target/ignibyte";

/// The folder, in [`SCRATCH`], of the objects of files no commit has.
const OBJECTS: &str = "objects";

/// The variable that names a further folder of objects git reads.
const ALTERNATES: &str = "GIT_ALTERNATE_OBJECT_DIRECTORIES";

/// The command that makes an app's first commit.
pub(crate) const FIRST: &str = "`git add -A && git commit -m \"Make the app\"`";

/// The folder of what `ignibyte` writes for itself in the app at `root`, made
/// when it is not there. Git ignores it, whatever the app says.
///
/// # Errors
///
/// [`Error::Io`] when it cannot be made.
pub(crate) fn scratch(root: &Path) -> Result<PathBuf, Error> {
    let fault = || Error::io(format!("make {SCRATCH}"));
    let folder = root.join(SCRATCH);
    fs::create_dir_all(&folder).map_err(fault())?;
    let ignored = folder.join(".gitignore");
    if !ignored.exists() {
        fs::write(&ignored, "*\n").map_err(fault())?;
    }
    // Git reads a path from the top of its repository, which may be above.
    folder.canonicalize().map_err(fault())
}

/// `folder` as [`ALTERNATES`] names one, whatever is in its path.
fn quoted(folder: &str) -> String {
    format!("\"{}\"", folder.replace('\\', "\\\\").replace('"', "\\\""))
}

/// What `git` prints for `arguments` in the app at `root`, with `index` as
/// its index when one is given.
///
/// # Errors
///
/// [`Error::Refused`] with git's own reason when it fails.
fn asked(root: &Path, arguments: &[&str], index: Option<&Path>) -> Result<String, Error> {
    let mut command = command(root, arguments);
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    printed(command, arguments)
}

/// What `command`, git with `arguments`, prints.
fn printed(mut command: Command, arguments: &[&str]) -> Result<String, Error> {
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

/// `git` with `arguments` in the app at `root`.
fn command(root: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.args(arguments).current_dir(root);
    // A hook runs with git's own variables, which would name another tree.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    command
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

/// The text of each of `objects`, files git holds, in order.
///
/// # Errors
///
/// [`Error::Refused`] when git fails, or lacks one of them.
pub(crate) fn texts(root: &Path, objects: &[&str]) -> Result<Vec<String>, Error> {
    let mut out = Vec::with_capacity(objects.len());
    // Git reads a hash while it writes a file: so few are asked for at once
    // that they all wait in the pipe.
    for some in objects.chunks(AT_ONCE) {
        let printed = answered(root, &["cat-file", "--batch"], &some.join("\n"))?;
        let mut rest = printed.as_slice();
        for object in some {
            // `<object> blob <size>\n<bytes>\n`
            let missing = || Error::Refused(format!("git does not hold the file {object}"));
            let end = rest.iter().position(|byte| *byte == b'\n');
            let (head, after) = end
                .and_then(|end| rest.split_at_checked(end))
                .ok_or_else(missing)?;
            let size: usize = String::from_utf8_lossy(head)
                .split_once(" blob ")
                .and_then(|(_, size)| size.parse().ok())
                .ok_or_else(missing)?;
            let after = after.get(1..).unwrap_or_default();
            let (text, after) = after.split_at_checked(size).ok_or_else(missing)?;
            out.push(String::from_utf8_lossy(text).into_owned());
            rest = after.get(1..).unwrap_or_default();
        }
    }
    Ok(out)
}

/// The hash git has of what the file at `path` holds, in the repository of the app
/// at `root`.
///
/// # Errors
///
/// [`Error::Refused`] when git fails, as for a file that is not there.
pub(crate) fn hash(root: &Path, path: &Path) -> Result<String, Error> {
    let path = path.to_string_lossy();
    asked(root, &["hash-object", "--no-filters", "--", &path], None)
        .map(|hash| hash.trim().to_owned())
}

/// Writes each text file of a spec, a page or the app's code that the commit
/// `commit` holds into the folder `to`, by its path in the app.
///
/// # Errors
///
/// [`Error::Refused`] when git fails, and [`Error::Io`] when a file cannot be
/// written.
pub(crate) fn sources(
    root: &Path,
    commit: &str,
    is_wanted: impl Fn(&str) -> bool,
    to: &Path,
) -> Result<(), Error> {
    let listing = listing_of(root, commit)?;
    let wanted: Vec<(&str, &str)> = listing
        .plain()
        .filter(|(path, _)| is_wanted(path))
        .collect();
    let objects: Vec<&str> = wanted.iter().map(|(_, object)| *object).collect();
    let texts = texts(root, &objects)?;
    fs::create_dir_all(to).map_err(Error::io(format!("create {}", to.display())))?;
    let files = wanted.iter().zip(texts);
    for ((path, _), text) in files {
        let file = to.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)
                .map_err(Error::io(format!("create {}", parent.display())))?;
        }
        fs::write(&file, text).map_err(Error::io(format!("write {}", file.display())))?;
    }
    Ok(())
}

/// What `git` prints for `arguments` in the app at `root`, given `text`.
fn answered(root: &Path, arguments: &[&str], text: &str) -> Result<Vec<u8>, Error> {
    use std::io::Write as _;

    let failed = |error: std::io::Error| Error::Refused(format!("`git` cannot be run: {error}"));
    let mut command = command(root, arguments);
    // Git's own objects are read first, so none here stands in for a commit's.
    let objects = root.join(SCRATCH).join(OBJECTS);
    if let Ok(objects) = objects.canonicalize() {
        command.env(ALTERNATES, quoted(&objects.to_string_lossy()));
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    // Closed at the end of the statement, by which git knows that is all.
    if let Some(mut input) = child.stdin.take() {
        writeln!(input, "{text}").map_err(failed)?;
    }
    Ok(child.wait_with_output().map_err(failed)?.stdout)
}

/// The tree of what is staged in the app's repository: the one `git commit`
/// makes a commit of. The index is copied, and the app's own is never touched.
///
/// # Errors
///
/// [`Error::Refused`] when git fails, as for a merge with a conflict left, and
/// [`Error::Io`] when the index cannot be copied.
pub(crate) fn staged(root: &Path) -> Result<String, Error> {
    let folder = folder(root)?;
    let index = folder.join(format!("ignibyte-staged-{}", std::process::id()));
    fs::copy(folder.join("index"), &index).map_err(Error::io("copy what is staged"))?;
    let tree = asked(root, &["write-tree"], Some(&index));
    let _ = fs::remove_file(&index);
    tree.map(|tree| tree.trim().to_owned())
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
    /// Each plain file, a link and a repository within aside, with the hash of
    /// what it holds.
    pub(crate) fn plain(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().filter_map(|(path, held)| {
            let (mode, object) = held.split_once(' ')?;
            mode.starts_with("100").then_some((path.as_str(), object))
        })
    }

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
        self.digest_where(|path| counting.counts(path))
    }

    /// The digest of the pages a reader reads, which the app's tree leaves out: all of
    /// `docs/`, and the Markdown at its top but [`GAPS`].
    pub(crate) fn pages(&self) -> String {
        self.digest_where(|path| Area::of(path) == Area::Prose && path != GAPS)
    }

    /// The digest of the files whose path `is_wanted`, each with its mode and what it
    /// holds.
    fn digest_where(&self, is_wanted: impl Fn(&str) -> bool) -> String {
        let mut lines: Vec<String> = self
            .files
            .iter()
            .filter(|(path, _)| is_wanted(path))
            .map(|(path, held)| format!("{path}\0{held}\n"))
            .collect();
        lines.sort();
        rustal_wf::digest(&lines.concat())
    }
}

/// The app's files as they are on disk: each one git would keep.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn listing(root: &Path) -> Result<Listing, Error> {
    let scratch = scratch(root)?;
    let index = scratch.join(format!("index-{}", std::process::id()));
    let objects = scratch.join(OBJECTS);
    fs::create_dir_all(&objects).map_err(Error::io(format!("create {}", objects.display())))?;
    let own = asked(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "objects",
        ],
        None,
    )?;
    // The app's own index is never touched, nor its objects.
    let add = ["add", "--all", "--", "."];
    let mut adding = command(root, &add);
    adding
        .env("GIT_INDEX_FILE", &index)
        .env("GIT_OBJECT_DIRECTORY", &objects)
        .env(ALTERNATES, quoted(own.trim_end_matches('\n')));
    let listed = printed(adding, &add).and_then(|_| {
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
