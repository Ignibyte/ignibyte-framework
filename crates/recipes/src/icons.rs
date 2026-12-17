//! The icons of an app: each one its templates and its specs name, with its
//! drawing, in one generated component. A page is sent only those it draws.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

use ignibyte_views::call;
use ignibyte_views::component;
use ignibyte_views::component::Declaration;
use ignibyte_views::component::Kind;
use ignibyte_views::icons;
use serde::Deserialize;

use crate::catalog;
use crate::catalog::Kind as Write;
use crate::catalog::Recipe;
use crate::engine;
use crate::engine::Planned;
use crate::error::Error;
use crate::module;
use crate::shell;

/// The shell's output that is the file.
const OUTPUT: &str = "icons";

/// The folder of the app's templates, and of a module's in the module.
const VIEWS: &str = "resources/views";

/// What a template's file name ends in.
const TEMPLATE: &str = ".html";

/// What a page's spec and an entity's end in.
const SPECS: [(&str, &str); 2] = [("pages", ".page.toml"), ("entities", ".entity.toml")];

/// What of a spec names an icon.
#[derive(Debug, Deserialize)]
struct Entry {
    /// The icon of its link in the nav.
    icon: Option<String>,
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
    let is_made = plan.iter().any(|planned| planned.recipe == recipe.id);
    if is_made || shell::present(root)? {
        let file = file(&recipe, &names(&texts(root, &plan)?))?;
        plan.push(file);
    }
    Ok(plan)
}

/// The text of each file that may name an icon, by its path, as it will be: a
/// seam as the app has it, and any other as `plan` writes it.
fn texts(root: &Path, plan: &[Planned]) -> Result<BTreeMap<String, String>, Error> {
    let mut places = vec![String::new()];
    places.extend(
        module::names(root)?
            .iter()
            .map(|name| format!("modules/{name}/")),
    );
    let mut paths = Vec::new();
    for place in &places {
        for (folder, suffix) in SPECS {
            let folder = format!("{place}{folder}");
            for stem in engine::stems(&root.join(&folder), suffix)? {
                paths.push(format!("{folder}/{stem}{suffix}"));
            }
        }
        for file in engine::within(&root.join(format!("{place}{VIEWS}")))? {
            paths.push(format!("{place}{VIEWS}/{file}"));
        }
    }
    let mut out = BTreeMap::new();
    for path in paths {
        if names_one(&path) {
            let text = engine::read(&root.join(&path))?.unwrap_or_default();
            out.insert(path, text);
        }
    }
    for planned in plan.iter().filter(|planned| names_one(&planned.path)) {
        if planned.kind == Write::Generated || !out.contains_key(&planned.path) {
            out.insert(planned.path.clone(), planned.text.clone());
        }
    }
    Ok(out)
}

/// Whether the file at `path` may name an icon.
fn names_one(path: &str) -> bool {
    (path.ends_with(TEMPLATE) && path.contains(VIEWS))
        || SPECS.iter().any(|(_, suffix)| path.ends_with(suffix))
}

/// The icons `texts` name: those a spec has for its link, those a component says
/// it draws, and those a component is given.
fn names(texts: &BTreeMap<String, String>) -> BTreeSet<String> {
    let declared: BTreeMap<String, Declaration> = texts
        .iter()
        .filter_map(|(path, text)| {
            let declared = component::declaration(text).ok().flatten()?;
            Some((template(path)?, declared))
        })
        .collect();
    let mut out: BTreeSet<String> = declared
        .values()
        .flat_map(|declared| declared.icons.iter().cloned())
        .collect();
    for (path, text) in texts {
        if !path.ends_with(TEMPLATE) {
            // A spec that is not TOML is refused by its own recipe.
            let entry: Option<Entry> = toml::from_str(text).ok();
            out.extend(entry.and_then(|entry| entry.icon));
            continue;
        }
        for call in call::calls(text) {
            let Some(declared) = declared.get(&call.template) else {
                continue;
            };
            let given = call.given.iter().enumerate();
            for (at, (key, value)) in given {
                let prop = match key {
                    Some(key) => declared.prop(key),
                    None => declared.props.get(at),
                };
                match prop.map(|prop| &prop.kind) {
                    Some(Kind::Icon) => {
                        out.insert(value.trim_matches(['"', '\'']).to_owned());
                    }
                    Some(Kind::List) => out.extend(call::icons_in(value)),
                    _ => {}
                }
            }
        }
    }
    out
}

/// The name templates call the file at `path` by: `components.ui.button`.
fn template(path: &str) -> Option<String> {
    let (place, inside) = path.split_once(VIEWS)?;
    let name = inside
        .trim_start_matches('/')
        .strip_suffix(TEMPLATE)?
        .replace('/', ".");
    Some(match place.trim_end_matches('/').strip_prefix("modules/") {
        Some(module) => format!("{module}::{name}"),
        None => name,
    })
}

/// The component that draws `names`; a name that is no icon is the `views`
/// detector's to refuse.
fn file(recipe: &Recipe, names: &BTreeSet<String>) -> Result<Planned, Error> {
    let output = recipe.output(OUTPUT)?;
    let mut arms = String::new();
    for name in names {
        if let Some(drawing) = icons::drawing(name) {
            let word = if arms.is_empty() { "if" } else { "elif" };
            arms.push_str(&format!("{{%- {word} name == \"{name}\" -%}}\n{drawing}\n"));
        }
    }
    if !arms.is_empty() {
        arms.push_str("{%- endif -%}\n");
    }
    Ok(Planned {
        path: output.path.clone(),
        kind: output.kind,
        recipe: recipe.id.clone(),
        text: format!(
            "{{# @generated by `ignibyte make:shell` (recipe `shell`). Never edit this file: \
             `ignibyte regenerate` rewrites it. -#}}\n\
             {{#\n\
             The shapes of each icon the app names, from lucide (ISC). `ignibyte regenerate` adds \
             one that is new.\n\n\
             @prop name: text -- Which one.\n\
             -#}}\n\
             {{% macro icons(name) -%}}\n{arms}{{%- endmacro %}}\n"
        ),
        region: None,
        anchor: None,
    })
}
