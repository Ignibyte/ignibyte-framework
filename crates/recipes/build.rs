//! Embeds the recipe folders: writes `$OUT_DIR/recipes.rs`, which holds
//! `recipes/catalog.toml`, each `recipes/<id>/recipe.toml` and the files of
//! its `templates/`, each by its name, so an installed `ignibyte` carries
//! every recipe. A folder's goldens are never embedded.

use std::error::Error;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    use std::fmt::Write as _;

    let recipes = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?).join("recipes");
    println!("cargo::rerun-if-changed={}", recipes.display());
    let catalog = recipes.join("catalog.toml").display().to_string();
    let mut out = format!(
        "/// `recipes/catalog.toml`.\nconst CATALOG: &str = include_str!({catalog:?});\n\n\
         /// A recipe folder: its id, its `recipe.toml`, and its templates by name.\n\
         type Folder = (&'static str, &'static str, &'static [(&'static str, &'static str)]);\n\n\
         /// Each recipe folder.\nconst FOLDERS: &[Folder] = &[\n"
    );
    let folders = sorted(&recipes)?
        .into_iter()
        .filter(|path| path.join("recipe.toml").is_file());
    for folder in folders {
        let id = folder
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let recipe = folder.join("recipe.toml").display().to_string();
        write!(out, "    ({id:?}, include_str!({recipe:?}), &[")?;
        for template in sorted(&folder.join("templates"))? {
            let name = template
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let path = template.display().to_string();
            write!(out, "({name:?}, include_str!({path:?})), ")?;
        }
        out.push_str("]),\n");
    }
    out.push_str("];\n");
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR")?).join("recipes.rs"),
        out,
    )?;
    Ok(())
}

/// The entries of `dir` in name order, dotfiles aside; none when it does
/// not exist.
fn sorted(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(out),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if !hidden {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}
