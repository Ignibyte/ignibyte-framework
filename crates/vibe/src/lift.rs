//! The components a draft declares, each lifted whole into a file of the
//! app's library.

use std::collections::BTreeSet;

use crate::draft::Draft;
use crate::draft::Import;
use crate::draft::Stated;
use crate::fault::Fault;

/// The elements a lifted component may not make, each with what it uses.
const MADE: [(&str, &str); 8] = [
    ("button", "the library's `Button`"),
    ("input", "the library's `Field`"),
    ("select", "the library's `Select`"),
    ("textarea", "the library's `Textarea`"),
    ("table", "the library's `Table`"),
    ("form", "a page of its own, `ignibyte make:form`"),
    ("h1", "the page's title"),
    ("nav", "the layout's nav"),
];

/// The module of the lifted component `name`.
pub(crate) fn module(name: &str) -> String {
    let mut kebab = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && !kebab.is_empty() {
            kebab.push('-');
        }
        kebab.push(c.to_ascii_lowercase());
    }
    format!("@/components/app/{kebab}")
}

/// The declarations of `draft` that `uses` needs, its own needs included, in
/// order. A component is listed and not followed: it is in a file of its own.
pub(crate) fn needed<'draft>(draft: &'draft Draft, uses: &BTreeSet<String>) -> Vec<&'draft Stated> {
    let mut named = uses.clone();
    loop {
        let more: Vec<&String> = draft
            .stated
            .iter()
            .filter(|one| named.contains(&one.name) && !one.is_component())
            .flat_map(|one| &one.uses)
            .filter(|name| !named.contains(*name))
            .collect();
        if more.is_empty() {
            break;
        }
        let more: Vec<String> = more.into_iter().cloned().collect();
        named.extend(more);
    }
    draft
        .stated
        .iter()
        .filter(|one| named.contains(&one.name))
        .collect()
}

/// The imports of `draft` that `stated` and `uses` need, each with the names
/// it is needed for.
pub(crate) fn imported<'draft>(
    draft: &'draft Draft,
    uses: &BTreeSet<String>,
    stated: &[&Stated],
) -> Vec<(&'draft Import, Vec<String>)> {
    draft
        .imports
        .iter()
        .filter_map(|import| {
            let names: Vec<String> = import
                .names
                .iter()
                .filter(|name| {
                    uses.contains(*name)
                        || stated
                            .iter()
                            .any(|one| !one.is_component() && one.uses.contains(*name))
                })
                .cloned()
                .collect();
            (!names.is_empty()).then_some((import, names))
        })
        .collect()
}

/// The file of the component `one` of `draft`, which the draft of the page
/// `page` declares.
///
/// # Errors
///
/// A [`Fault`] for each element it makes that the library has.
pub(crate) fn component(draft: &Draft, one: &Stated, page: &str) -> Result<String, Vec<Fault>> {
    let faults: Vec<Fault> = one
        .elements
        .iter()
        .filter_map(|(line, tag)| {
            let (_, with) = MADE.iter().find(|(made, _)| made == tag)?;
            let says = format!("`{}` makes its own `{tag}`; use {with}", one.name);
            Some(Fault::new(*line, says))
        })
        .collect();
    if !faults.is_empty() {
        return Err(faults);
    }
    let needed = needed(draft, &one.uses);
    let mut imports: Vec<String> = imported(draft, &one.uses, &needed)
        .into_iter()
        .map(|(import, names)| {
            if import.plain && !import.text.contains("type ") {
                format!(
                    "import {{ {} }} from '{}';",
                    names.join(", "),
                    import.module
                )
            } else {
                import.text.clone()
            }
        })
        .collect();
    let (components, kept): (Vec<&Stated>, Vec<&Stated>) =
        needed.into_iter().partition(|other| other.is_component());
    imports.extend(
        components
            .iter()
            .filter(|other| other.name != one.name)
            .map(|other| {
                format!(
                    "import {{ {} }} from '{}';",
                    other.name,
                    module(&other.name)
                )
            }),
    );
    let mut text = format!(
        "// The `{}` component, from the draft of the page `{page}`. This file is the app's: \
         `ignibyte make:page` wrote it once.\n\n",
        one.name
    );
    for import in &imports {
        text.push_str(import);
        text.push('\n');
    }
    if !imports.is_empty() {
        text.push('\n');
    }
    for other in kept {
        if let Some(comment) = &other.comment {
            text.push_str(comment);
            text.push('\n');
        }
        text.push_str(&other.text);
        text.push_str("\n\n");
    }
    if let Some(comment) = &one.comment {
        text.push_str(comment);
        text.push('\n');
    }
    text.push_str(&one.text);
    text.push_str(&format!("\n\nexport {{ {} }};\n", one.name));
    Ok(text)
}
