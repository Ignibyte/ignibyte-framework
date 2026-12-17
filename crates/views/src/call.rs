//! What a template gives the components it draws, and its layout.

use crate::code;
use crate::code::Value;
use crate::component::Declaration;
use crate::component::Kind;
use crate::component::Prop;
use crate::icons;
use crate::template;
use crate::template::Shape;

/// A component drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The component's template, as `components.ui.button`.
    pub template: String,
    /// Its macro.
    pub name: String,
    /// The line it is drawn at, from 1.
    pub line: usize,
    /// Whether something stands in it: it is drawn by `{% call %}`.
    pub is_filled: bool,
    /// What it is given: each with its name, when it has one, and its value as it
    /// is written.
    pub given: Vec<(Option<String>, String)>,
}

/// A macro by the name a template calls it.
struct Import {
    /// The name here: `button`, or for a whole template `ui.`.
    alias: String,
    /// Its template.
    template: String,
    /// Its own name; none for a whole template.
    name: Option<String>,
}

/// Each component the template `source` draws, in order.
#[must_use]
pub fn calls(source: &str) -> Vec<Call> {
    let pieces = template::pieces(source);
    let imports: Vec<Import> = pieces
        .iter()
        .filter(|piece| piece.shape == Shape::Tag)
        .flat_map(|piece| imports(&piece.text))
        .collect();
    let mut out = Vec::new();
    for piece in pieces {
        if !matches!(piece.shape, Shape::Print | Shape::Tag) {
            continue;
        }
        let mut is_filled = piece.shape == Shape::Tag && template::word(&piece.text) == "call";
        for (at, path) in called(&piece.text) {
            let Some((template, name)) = resolved(&imports, path) else {
                continue;
            };
            let before = piece.text.get(..at).unwrap_or_default();
            let after = piece.text.get(at + path.len()..).unwrap_or_default();
            out.push(Call {
                template,
                name,
                line: piece.line + before.matches('\n').count(),
                is_filled,
                given: code::arguments(code::group(after).unwrap_or_default()),
            });
            // The first is what the statement draws; the rest are in what it is
            // given.
            is_filled = false;
        }
    }
    out
}

/// The macros the statement `tag` imports.
fn imports(tag: &str) -> Vec<Import> {
    let word = template::word(tag);
    let rest = tag
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '+'))
        .strip_prefix(word)
        .unwrap_or_default()
        .trim_start();
    let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        return Vec::new();
    };
    let Some((template, rest)) = rest
        .get(1..)
        .and_then(|inside| inside.split_once(quote))
        .map(|(template, rest)| (template.to_owned(), rest.trim()))
    else {
        return Vec::new();
    };
    match word {
        "import" => rest
            .strip_prefix("as ")
            .map(|alias| Import {
                alias: format!("{}.", alias.trim()),
                template,
                name: None,
            })
            .into_iter()
            .collect(),
        "from" => rest
            .strip_prefix("import ")
            .unwrap_or_default()
            .split(',')
            .map(|one| {
                let (name, alias) = one.split_once(" as ").unwrap_or((one, one));
                Import {
                    alias: alias.trim().to_owned(),
                    template: template.clone(),
                    name: Some(name.trim().to_owned()),
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The template and the macro `path` names, as `button` or `ui.button`.
fn resolved(imports: &[Import], path: &str) -> Option<(String, String)> {
    imports.iter().rev().find_map(|import| match &import.name {
        Some(name) => (import.alias == path).then(|| (import.template.clone(), name.clone())),
        None => path
            .strip_prefix(&import.alias)
            .map(|name| (import.template.clone(), name.to_owned())),
    })
}

/// Each name in `text` that is called, with where it starts: `button`, `ui.tag`.
fn called(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (at, letter, _, is_text) in code::letters(text) {
        if !is_text && (letter.is_alphanumeric() || matches!(letter, '_' | '.')) {
            start = start.or(Some(at));
            continue;
        }
        if let Some(start) = start.take()
            && !is_text
            && letter == '('
        {
            out.push((start, text.get(start..at).unwrap_or_default()));
        }
    }
    out
}

/// What is wrong with what `call` gives a component that declares `declared`, one
/// line each.
#[must_use]
pub fn mistakes(call: &Call, declared: &Declaration) -> Vec<String> {
    let name = &call.name;
    let mut out = Vec::new();
    let mut named: Vec<&str> = Vec::new();
    for (at, (key, value)) in call.given.iter().enumerate() {
        let prop = match key {
            Some(key) => declared.prop(key),
            None => declared.props.get(at),
        };
        let Some(prop) = prop else {
            out.push(match key {
                Some(key) => format!("`{name}` has no prop `{key}`; {}", listed(declared)),
                None => format!("`{name}` is given more than it takes; {}", listed(declared)),
            });
            continue;
        };
        named.push(&prop.name);
        out.extend(refused(prop, value).map(|why| format!("`{name}`: {why}")));
    }
    out.extend(
        declared
            .props
            .iter()
            .filter(|prop| prop.default.is_none() && !named.contains(&prop.name.as_str()))
            .map(|prop| format!("`{name}` needs `{}`: {}", prop.name, prop.about)),
    );
    match (&declared.slot, call.is_filled) {
        (Some(_), false) => out.push(format!(
            "`{name}` holds something, so it is drawn by `{{% call {name}(…) %}}`"
        )),
        (None, true) => out.push(format!(
            "`{name}` holds nothing, so it is drawn by `{{{{ {name}(…) }}}}`"
        )),
        (Some(_), true) | (None, false) => {}
    }
    out
}

/// The props of `declared` as a sentence.
fn listed(declared: &Declaration) -> String {
    if declared.props.is_empty() {
        return "it takes none".to_owned();
    }
    let names: Vec<&str> = declared
        .props
        .iter()
        .map(|prop| prop.name.as_str())
        .collect();
    format!("they are `{}`", names.join("`, `"))
}

/// The icons that the parts of the list `value`, as a template writes it, name:
/// what each has as its `icon`.
#[must_use]
pub fn icons_in(value: &str) -> Vec<String> {
    let named = value.split("\"icon\"").skip(1);
    named
        .filter_map(|rest| {
            let rest = rest.trim_start().strip_prefix(':')?.trim_start();
            let (icon, _) = rest.strip_prefix('"')?.split_once('"')?;
            Some(icon.to_owned()).filter(|icon| !icon.is_empty())
        })
        .collect()
}

/// Why `prop` cannot be `value`, as a template writes it; none when it can, or
/// when that is known only as the page is drawn.
#[must_use]
pub fn refused(prop: &Prop, value: &str) -> Option<String> {
    let name = &prop.name;
    let is_default = prop.default.as_deref() == Some(value);
    let wrong = |what: &str| Some(format!("`{name}` is {what}, and it is given `{value}`"));
    match (&prop.kind, Value::of(value)) {
        _ if is_default => None,
        (_, Value::Other)
        | (Kind::Data, _)
        | (Kind::Text, Value::Text(_) | Value::Number(_))
        | (Kind::Number, Value::Number(_))
        | (Kind::Flag, Value::Flag) => None,
        (Kind::List, Value::List) => icons_in(value)
            .iter()
            .find_map(|icon| icons::refused(icon))
            .map(|why| format!("`{name}`: {why}")),
        (Kind::Icon, Value::Text(icon)) => {
            icons::refused(&icon).map(|why| format!("`{name}`: {why}"))
        }
        (Kind::OneOf(words), Value::Text(word) | Value::Number(word)) => {
            let is_number = matches!(Value::of(value), Value::Number(_));
            let found = words
                .iter()
                .any(|one| *one == word && crate::component::is_number(one) == is_number);
            if found {
                None
            } else {
                wrong(&format!("one of `{}`", words.join("`, `")))
            }
        }
        (Kind::OneOf(words), _) => wrong(&format!("one of `{}`", words.join("`, `"))),
        (Kind::Text, _) => wrong("a text"),
        (Kind::Icon, _) => wrong("the name of an icon"),
        (Kind::Number, _) => wrong("a whole number"),
        (Kind::Flag, _) => wrong("`true` or `false`"),
        (Kind::List, _) => wrong("a list"),
    }
}

/// Each name the template `source` sets for its layout, outside every block, with
/// its value as it is written and its line. One that is set to a captured text
/// has no value.
#[must_use]
pub fn sets(source: &str) -> Vec<(String, String, usize)> {
    let mut depth: usize = 0;
    let mut out = Vec::new();
    for piece in template::pieces(source) {
        if piece.shape != Shape::Tag {
            continue;
        }
        match template::word(&piece.text) {
            "block" | "macro" | "call" => depth += 1,
            "endblock" | "endmacro" | "endcall" => depth = depth.saturating_sub(1),
            "set" if depth == 0 => {
                let code = piece
                    .text
                    .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '+'))
                    .trim_start_matches("set")
                    .trim_start();
                let (names, value) = code.split_once('=').unwrap_or((code, ""));
                let value = value.trim().to_owned();
                out.extend(
                    names
                        .split(',')
                        .map(|name| (name.trim().to_owned(), value.clone(), piece.line)),
                );
            }
            _ => {}
        }
    }
    out
}
