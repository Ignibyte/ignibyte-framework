//! What a template draws, its own and by the macros it calls and the templates it
//! includes. What it only imports, defines or says in a comment is not drawn.

use std::collections::BTreeSet;
use std::fmt::Write;

use ignibyte_views::call;
use ignibyte_views::template;
use ignibyte_views::template::Shape;

use super::names;

/// What is drawn: a template, and its macro, or none for what stands in no macro.
pub(super) type Part = (String, Option<String>);

/// Whether what `first` draws reads the property `name` of a value. `source` gives a
/// template's text by its name, and none for one that is not the app's.
pub(super) fn reads<'source>(
    first: Part,
    name: &str,
    source: impl Fn(&str) -> Option<&'source str>,
) -> bool {
    let mut pending = vec![first];
    let mut seen: BTreeSet<Part> = BTreeSet::new();
    while let Some(part) = pending.pop() {
        // Two that draw each other are each read once.
        if !seen.insert(part.clone()) {
            continue;
        }
        let (template, of) = &part;
        let Some(text) = source(template) else {
            continue;
        };
        let text = code(template, text, of.as_deref());
        if is_read(&text, name) {
            return true;
        }
        let called = call::calls(&text).into_iter();
        pending.extend(called.map(|call| (call.template, Some(call.name))));
        let shared = names::names(&text).shares.into_iter();
        pending.extend(shared.map(|(name, _)| (name, None)));
    }
    false
}

/// The prints and the statements of the macro `of` in `source`, or of what stands in no
/// macro, after the imports they are called by. The macros of `template` itself, which
/// are called with no import, are imported from it.
fn code(template: &str, source: &str, of: Option<&str>) -> String {
    let mut imports = String::new();
    let mut body = String::new();
    let mut open: Vec<String> = Vec::new();
    for piece in template::pieces(source) {
        let whole = match piece.shape {
            Shape::Print => format!("{{{{{}}}}}", piece.text),
            Shape::Tag => format!("{{%{}%}}", piece.text),
            Shape::Text | Shape::Comment => continue,
        };
        let word = match piece.shape {
            Shape::Tag => template::word(&piece.text),
            Shape::Text | Shape::Print | Shape::Comment => "",
        };
        match word {
            // What stands between these is text, which is left out.
            "raw" | "endraw" => {}
            "macro" => {
                let name = defined(&piece.text);
                // A write to a string cannot fail.
                let _ = write!(imports, "{{% from \"{template}\" import {name} %}}");
                open.push(name.to_owned());
            }
            "endmacro" => {
                open.pop();
            }
            "import" | "from" if open.is_empty() => imports.push_str(&whole),
            _ if open.last().map(String::as_str) == of => body.push_str(&whole),
            _ => {}
        }
    }
    imports + &body
}

/// The name of the macro the statement `tag` begins.
fn defined(tag: &str) -> &str {
    let named = tag.split_once("macro").map_or("", |(_, rest)| rest);
    named.split('(').next().unwrap_or_default().trim()
}

/// Whether `code` reads the property `name` of a value: `field.name`, or the whole text
/// `"name"` that a filter or an index is given. A longer name, a prop of that name and
/// the template an import names are none.
fn is_read(code: &str, name: &str) -> bool {
    template::pieces(code)
        .iter()
        .filter(|piece| {
            let word = template::word(&piece.text);
            piece.shape == Shape::Print
                || !matches!(word, "import" | "from" | "include" | "extends")
        })
        .any(|piece| {
            piece.text.match_indices(name).any(|(at, _)| {
                let before = piece.text.get(..at).and_then(|text| text.chars().last());
                let after = piece.text.get(at + name.len()..);
                let after = after.and_then(|text| text.chars().next());
                match before {
                    Some('.') => !after.is_some_and(|c| c.is_alphanumeric() || c == '_'),
                    Some('"' | '\'') => after == before,
                    _ => false,
                }
            })
        })
}
