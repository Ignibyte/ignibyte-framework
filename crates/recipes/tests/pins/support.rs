//! What the pins share: a scratch copy of an app, a run of `ignibyte` in
//! it, and the comparison of two trees.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The files of a tree, by their paths in it.
pub(crate) type Tree = BTreeMap<String, Vec<u8>>;

/// What a run of `ignibyte` gave.
pub(crate) struct Run {
    /// The exit code.
    pub(crate) code: Option<i32>,
    /// What it printed.
    pub(crate) stdout: String,
    /// What it printed as its reason.
    pub(crate) stderr: String,
}

/// A folder of this crate, by its path in it.
pub(crate) fn folder(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The seed: a Laravel Rust app cut down to what the recipes read.
pub(crate) fn seed() -> PathBuf {
    folder("tests/pins/fixtures/seed")
}

/// A fresh folder named `name` holding a copy of `from`.
pub(crate) fn scratch(name: &str, from: &Path) -> Result<PathBuf, String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir)
            .map_err(|error| format!("cannot clear {}: {error}", dir.display()))?;
    }
    copy(from, &dir)?;
    Ok(dir)
}

/// Copies the tree `from` over the tree `to`.
pub(crate) fn copy(from: &Path, to: &Path) -> Result<(), String> {
    for (path, bytes) in tree(from)? {
        let target = to.join(&path);
        let parent = target
            .parent()
            .ok_or_else(|| format!("{path} has no folder"))?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        fs::write(&target, bytes)
            .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
    }
    Ok(())
}

/// Every file under `dir`.
pub(crate) fn tree(dir: &Path) -> Result<Tree, String> {
    let mut out = Tree::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let entries = fs::read_dir(&next)
            .map_err(|error| format!("cannot list {}: {error}", next.display()))?;
        for entry in entries {
            let path = entry
                .map_err(|error| format!("cannot list {}: {error}", next.display()))?
                .path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let name = path
                .strip_prefix(dir)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .into_owned();
            let bytes = fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            out.insert(name, bytes);
        }
    }
    Ok(out)
}

/// Runs `ignibyte` with `arguments` in the app at `app`.
pub(crate) fn run(app: &Path, arguments: &[&str]) -> Result<Run, String> {
    let output = Command::new(env!("CARGO_BIN_EXE_ignibyte"))
        .args(arguments)
        .current_dir(app)
        // A pin says what the app's `.env` holds.
        .env_remove("DATABASE_URL")
        .env_remove("SCENARIO_DATABASE_URL")
        .output()
        .map_err(|error| format!("cannot run ignibyte: {error}"))?;
    Ok(Run {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Runs `ignibyte` with `arguments` in `app`, and fails unless it exits 0.
pub(crate) fn done(app: &Path, arguments: &[&str]) -> Result<Run, String> {
    let run = run(app, arguments)?;
    match run.code {
        Some(0) => Ok(run),
        code => Err(format!(
            "`ignibyte {}` exited {code:?}: {}",
            arguments.join(" "),
            run.stderr
        )),
    }
}

/// How `found` differs from `wanted`, one line a file; none when they are
/// the same tree.
pub(crate) fn differences(wanted: &Tree, found: &Tree) -> Vec<String> {
    let mut out = Vec::new();
    for (path, bytes) in wanted {
        match found.get(path) {
            None => out.push(format!("missing {path}")),
            Some(other) if other != bytes => {
                let at = bytes
                    .iter()
                    .zip(other)
                    .position(|(a, b)| a != b)
                    .unwrap_or(bytes.len().min(other.len()));
                out.push(format!("changed {path} (first difference at byte {at})"));
            }
            Some(_) => {}
        }
    }
    out.extend(
        found
            .keys()
            .filter(|path| !wanted.contains_key(*path))
            .map(|path| format!("extra {path}")),
    );
    out
}

/// Holds the tree at `app` to the golden at `golden`. With
/// `IGNIBYTE_GOLDEN=write` in the environment it writes the golden instead,
/// which is how `just goldens` makes one.
pub(crate) fn hold(golden: &Path, app: &Path) -> Result<(), String> {
    let found = tree(app)?;
    if std::env::var("IGNIBYTE_GOLDEN").as_deref() == Ok("write") {
        if golden.exists() {
            fs::remove_dir_all(golden)
                .map_err(|error| format!("cannot clear {}: {error}", golden.display()))?;
        }
        return copy(app, golden);
    }
    let wanted = tree(golden)?;
    let lines = differences(&wanted, &found);
    if lines.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} is not what the recipe writes; `just goldens` rewrites it, and the diff is the review:\n  {}",
            golden.display(),
            lines.join("\n  ")
        ))
    }
}

/// Replaces `from` with `to` in the app's file `path`.
pub(crate) fn edit(app: &Path, path: &str, from: &str, to: &str) -> Result<(), String> {
    let file = app.join(path);
    let text = fs::read_to_string(&file).map_err(|error| format!("cannot read {path}: {error}"))?;
    if !text.contains(from) {
        return Err(format!(
            "{path} does not hold `{from}`, which the case replaces"
        ));
    }
    fs::write(&file, text.replace(from, to))
        .map_err(|error| format!("cannot write {path}: {error}"))
}

/// Runs `arguments` in `app` and holds the run to exit 1, each of `wanted`
/// in its reason, and no file written. `target/ignibyte/` is no file of the
/// app's: git ignores it, and `ignibyte` works there.
pub(crate) fn refused(app: &Path, arguments: &[&str], wanted: &[&str]) -> Result<(), String> {
    let kept = || {
        tree(app).map(|mut files| {
            files.retain(|path, _| !path.starts_with("target/ignibyte/"));
            files
        })
    };
    let before = kept()?;
    let run = run(app, arguments)?;
    let command = arguments.join(" ");
    if run.code != Some(1) {
        return Err(format!(
            "`ignibyte {command}` exited {:?}, not 1: {}",
            run.code, run.stderr
        ));
    }
    for want in wanted {
        if !run.stderr.contains(want) {
            return Err(format!(
                "`ignibyte {command}` does not say `{want}`; it says: {}",
                run.stderr
            ));
        }
    }
    let written = differences(&before, &kept()?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "`ignibyte {command}` refused and still wrote:\n  {}",
            written.join("\n  ")
        ))
    }
}

/// Holds `found` to the committed file `path` of this crate, or writes it
/// there when `IGNIBYTE_GOLDEN` is `write`.
pub(crate) fn hold_text(path: &str, found: &str) -> Result<(), String> {
    let file = folder(path);
    if std::env::var("IGNIBYTE_GOLDEN").as_deref() == Ok("write") {
        return fs::write(&file, found).map_err(|error| format!("cannot write {path}: {error}"));
    }
    let wanted = fs::read_to_string(&file).map_err(|error| format!("{path}: {error}"))?;
    if wanted == found {
        Ok(())
    } else {
        Err(format!(
            "{path} is\n{wanted}\nand what was found is\n{found}\n`just goldens` rewrites it, for review"
        ))
    }
}
