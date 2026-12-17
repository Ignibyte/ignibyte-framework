//! The pieces of a Jinja template, in order.

/// What a piece of a template is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The HTML between the rest.
    Text,
    /// A value printed: what is between `{{` and `}}`.
    Print,
    /// A statement: what is between `{%` and `%}`.
    Tag,
    /// A comment: what is between `{#` and `#}`.
    Comment,
}

/// One piece of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// What it is.
    pub shape: Shape,
    /// Its text, without the marks around it.
    pub text: String,
    /// The line it starts on, from 1.
    pub line: usize,
}

/// The pieces of `source`. What is between `{% raw %}` and `{% endraw %}` is
/// text. A piece with no end runs to the end of the source: whether the template
/// is whole is the engine's to say.
#[must_use]
pub fn pieces(source: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut left = source;
    let mut line = 1;
    let mut is_raw = false;
    while !left.is_empty() {
        let (shape, text, rest) = next(left, is_raw);
        let taken = left.len() - rest.len();
        if shape == Shape::Tag {
            is_raw = word(text) == "raw";
        }
        if !text.is_empty() {
            out.push(Piece {
                shape,
                text: text.to_owned(),
                line,
            });
        }
        line += left.get(..taken).unwrap_or_default().matches('\n').count();
        left = rest;
    }
    out
}

/// The first word of a statement: `if`, `block`, `raw`.
#[must_use]
pub fn word(tag: &str) -> &str {
    tag.trim_start_matches(['-', '+'])
        .split_whitespace()
        .next()
        .unwrap_or_default()
}

/// The first piece of `left` and what is after it. In a raw part only the
/// statement that ends it is one.
fn next(left: &str, is_raw: bool) -> (Shape, &str, &str) {
    let marks = [
        ("{{", "}}", Shape::Print),
        ("{%", "%}", Shape::Tag),
        ("{#", "#}", Shape::Comment),
    ];
    for (open, close, shape) in marks {
        let Some(inside) = left.strip_prefix(open) else {
            continue;
        };
        let end = match shape {
            Shape::Comment => inside.find(close),
            Shape::Text | Shape::Print | Shape::Tag => closing(inside, close),
        };
        let (text, rest) = match end {
            Some(at) => (
                inside.get(..at).unwrap_or_default(),
                inside.get(at + close.len()..).unwrap_or_default(),
            ),
            None => (inside, ""),
        };
        if !is_raw || (shape == Shape::Tag && word(text) == "endraw") {
            return (shape, text, rest);
        }
    }
    // A mark that opens nothing here is text, so the next is looked for after
    // it.
    let start = left.chars().next().map_or(0, char::len_utf8);
    let after = left.get(start..).unwrap_or_default();
    let end = marks
        .iter()
        .filter_map(|(open, _, _)| after.find(open))
        .min()
        .map_or(left.len(), |at| at + start);
    (
        Shape::Text,
        left.get(..end).unwrap_or_default(),
        left.get(end..).unwrap_or_default(),
    )
}

/// Where `close` is in `code`, past any in a string and past the end of a
/// mapping in another, whose braces are no mark: `{"a": {"b": 1}}`.
fn closing(code: &str, close: &str) -> Option<usize> {
    let mut quote = None;
    let mut is_escaped = false;
    let mut depth = 0_usize;
    for (at, letter) in code.char_indices() {
        match quote {
            Some(_) if is_escaped => is_escaped = false,
            Some(_) if letter == '\\' => is_escaped = true,
            Some(open) if letter == open => quote = None,
            None if depth == 0 && code.get(at..).is_some_and(|rest| rest.starts_with(close)) => {
                return Some(at);
            }
            None if matches!(letter, '"' | '\'') => quote = Some(letter),
            None if matches!(letter, '{' | '[' | '(') => depth += 1,
            None if matches!(letter, '}' | ']' | ')') => depth = depth.saturating_sub(1),
            Some(_) | None => {}
        }
    }
    None
}
