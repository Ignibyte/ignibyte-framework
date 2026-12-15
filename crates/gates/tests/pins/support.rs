//! What the pins share.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_gates::files;

/// An app with a module, which only recipes wrote.
pub(crate) const MODULE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../recipes/recipes/module/golden"
);

/// What a mark starts with.
const MARK: &str = "caught: ";

/// A file, a line and a rule's name.
pub(crate) type Case = (PathBuf, usize, String);

/// Every marked line under `root`, each file relative to it.
pub(crate) fn marks(root: &Path) -> Result<BTreeSet<Case>, String> {
    let mut cases = BTreeSet::new();
    for path in files::files(root).map_err(|error| error.to_string())? {
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        for (index, line) in text.lines().enumerate() {
            let rule = line
                .split_once(MARK)
                .and_then(|(_, rules)| rules.split_whitespace().next());
            if let Some(rule) = rule {
                let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
                cases.insert((relative, index + 1, rule.to_owned()));
            }
        }
    }
    Ok(cases)
}

/// A fresh copy of the golden app at `golden`, in the folder `name` of
/// cargo's scratch folder.
pub(crate) fn copy(golden: &Path, name: &str) -> Result<PathBuf, String> {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let fault = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    if scratch.exists() {
        fs::remove_dir_all(&scratch).map_err(|error| fault(&scratch, error))?;
    }
    for path in files::files(golden).map_err(|error| error.to_string())? {
        let target = scratch.join(path.strip_prefix(golden).unwrap_or(&path));
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| fault(parent, error))?;
        }
        fs::copy(&path, &target).map_err(|error| fault(&target, error))?;
    }
    Ok(scratch)
}
