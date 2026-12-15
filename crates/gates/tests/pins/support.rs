//! What the pins share.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_gates::files;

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
