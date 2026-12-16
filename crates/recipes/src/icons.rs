//! The icons of an app: each one its specs and its React files name, imported
//! by one generated file, so the bundle holds those and no other.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use crate::catalog;
use crate::catalog::Kind;
use crate::engine;
use crate::engine::Planned;
use crate::error::Error;
use crate::module;
use crate::rules;

/// The shell's output that is the file.
const OUTPUT: &str = "icons";

/// The folders whose React files name icons, each with those in it.
const FOLDERS: [&str; 4] = [
    "resources/js/components/ui",
    "resources/js/components/app",
    "resources/js/layouts",
    "resources/js/pages",
];

/// What of a spec names an icon.
#[derive(Debug, Deserialize)]
struct Entry {
    /// The icon of its entry in the nav.
    icon: Option<String>,
}

/// Why `name` is refused as an icon; none when it is one.
pub(crate) fn refused(name: &str) -> Option<String> {
    if ignibyte_vibe::is_icon(name) {
        return None;
    }
    let near = ignibyte_vibe::near(name);
    let near = if near.is_empty() {
        String::new()
    } else {
        format!("; near it are `{}`", near.join("`, `"))
    };
    Some(format!(
        "`{name}` is no icon{near}; https://lucide.dev/icons shows them all"
    ))
}

/// `plan` with the app's icons, as the app will be once `plan` is written;
/// `plan` alone in an app without the shell.
///
/// # Errors
///
/// [`Error::Io`] when a file cannot be read, and [`Error::Recipe`] when the
/// shell's recipe has no such output.
pub(crate) fn with(root: &Path, mut plan: Vec<Planned>) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("shell")?;
    let output = recipe.output(OUTPUT)?;
    let shell = &recipe.output("layout")?.path;
    let has_shell = plan.iter().any(|planned| planned.path == *shell)
        || engine::read(&root.join(shell))?.is_some();
    if !has_shell {
        return Ok(plan);
    }
    let mut names = BTreeSet::new();
    for (path, text) in texts(root, &plan)? {
        if is_component(&path) {
            names.extend(ignibyte_vibe::icons(&text));
        } else {
            // A spec that is not TOML is refused by its own recipe.
            let entry: Option<Entry> = toml::from_str(&text).ok();
            names.extend(
                entry
                    .and_then(|entry| entry.icon)
                    .filter(|name| ignibyte_vibe::is_icon(name)),
            );
        }
    }
    plan.push(Planned {
        path: output.path.clone(),
        kind: output.kind,
        recipe: recipe.id,
        text: file(&names),
        region: None,
        anchor: None,
    });
    Ok(plan)
}

/// Each file that may name an icon, as it will be: a seam as the app has it,
/// and any other as `plan` writes it.
fn texts(root: &Path, plan: &[Planned]) -> Result<BTreeMap<String, String>, Error> {
    let modules = module::names(root)?;
    let mut folders: Vec<(String, &str)> = vec![
        ("pages".to_owned(), ".page.toml"),
        ("entities".to_owned(), ".entity.toml"),
    ];
    folders.extend(
        modules
            .iter()
            .map(|name| (format!("modules/{name}/entities"), ".entity.toml")),
    );
    for folder in FOLDERS {
        folders.push((folder.to_owned(), ".tsx"));
        for held in engine::folders(&root.join(folder))? {
            folders.push((format!("{folder}/{held}"), ".tsx"));
        }
    }
    let mut out = BTreeMap::new();
    for (folder, suffix) in &folders {
        for stem in engine::stems(&root.join(folder), suffix)? {
            let path = format!("{folder}/{stem}{suffix}");
            let text = engine::read(&root.join(&path))?.unwrap_or_default();
            out.insert(path, text);
        }
    }
    for planned in plan {
        let wanted = planned.path.ends_with(".page.toml")
            || planned.path.ends_with(".entity.toml")
            || (is_component(&planned.path)
                && FOLDERS
                    .iter()
                    .any(|folder| planned.path.starts_with(folder)));
        let is_kept = planned.kind == Kind::Seam && out.contains_key(&planned.path);
        if wanted && !is_kept {
            out.insert(planned.path.clone(), planned.text.clone());
        }
    }
    Ok(out)
}

/// The file that imports the icons `names`, in the app's own formatting.
fn file(names: &BTreeSet<String>) -> String {
    let mut components: Vec<String> = names
        .iter()
        .map(|name| ignibyte_vibe::icon_component(name))
        .collect();
    components.sort_by_key(|name| name.to_lowercase());
    let line = format!(
        "import {{ {} }} from 'lucide-react';\n",
        components.join(", ")
    );
    let import = if line.trim_end().len() <= rules::TS_WIDTH {
        line
    } else {
        let names: String = components
            .iter()
            .map(|name| format!("    {name},\n"))
            .collect();
        format!("import {{\n{names}}} from 'lucide-react';\n")
    };
    let entries: String = names
        .iter()
        .map(|name| {
            let key = if name.contains('-') {
                format!("'{name}'")
            } else {
                name.clone()
            };
            format!("    {key}: {},\n", ignibyte_vibe::icon_component(name))
        })
        .collect();
    format!(
        "// @generated by `ignibyte make:shell` (recipe `shell`). Never edit this file: \
         `ignibyte regenerate` rewrites it.\n\n{import}\n\
         /** Each icon the app names, by its name in lucide's set. `ignibyte regenerate` adds one \
         that is new. */\n\
         export const icons = {{\n{entries}}};\n\n\
         /** The name of an icon the app has. */\n\
         export type IconName = keyof typeof icons;\n"
    )
}

/// Whether the file at `path` is a React component's.
fn is_component(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|kind| kind == "tsx")
}
