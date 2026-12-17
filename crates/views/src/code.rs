//! The code between a template's marks, split where an expression's parts meet.

/// A value as a template writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    /// A text in quotes.
    Text(String),
    /// A whole number.
    Number(String),
    /// `true` or `false`.
    Flag,
    /// A list.
    List,
    /// A map.
    Map,
    /// Anything that is known only as the template is drawn.
    Other,
}

impl Value {
    /// The value `code` is.
    pub(crate) fn of(code: &str) -> Self {
        let code = code.trim();
        if let Some(text) = text(code) {
            return Self::Text(text);
        }
        let is_whole = |open, close| {
            code.starts_with(open) && after_group(code).is_some_and(str::is_empty) && {
                code.ends_with(close)
            }
        };
        match code {
            "true" | "false" | "True" | "False" => Self::Flag,
            _ if !code.is_empty() && code.chars().all(|c| c.is_ascii_digit()) => {
                Self::Number(code.to_owned())
            }
            _ if is_whole('[', ']') => Self::List,
            _ if is_whole('{', '}') => Self::Map,
            _ => Self::Other,
        }
    }
}

/// The text `code` is; none when it is more than one text in quotes.
fn text(code: &str) -> Option<String> {
    let quote = code.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let inside = code.get(1..)?.strip_suffix(quote)?;
    (!inside.contains(quote)).then(|| inside.to_owned())
}

/// Each letter of `code` with where it is, how many groups it stands in, and
/// whether it is in a text. A mark that opens or closes a group is counted as
/// standing outside it.
pub(crate) fn letters(code: &str) -> impl Iterator<Item = (usize, char, usize, bool)> {
    let mut quote: Option<char> = None;
    let mut is_escaped = false;
    let mut depth: usize = 0;
    code.char_indices().map(move |(at, letter)| {
        if let Some(open) = quote {
            if is_escaped {
                is_escaped = false;
            } else if letter == '\\' {
                is_escaped = true;
            } else if letter == open {
                quote = None;
            }
            return (at, letter, depth, true);
        }
        match letter {
            '"' | '\'' => {
                quote = Some(letter);
                (at, letter, depth, true)
            }
            '(' | '[' | '{' => {
                depth += 1;
                (at, letter, depth - 1, false)
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                (at, letter, depth, false)
            }
            _ => (at, letter, depth, false),
        }
    })
}

/// What stands in the group `code` opens with; none when it opens none, or the
/// group has no end.
pub(crate) fn group(code: &str) -> Option<&str> {
    let end = code.len() - after_group(code)?.len();
    code.get(1..end.checked_sub(1)?)
}

/// What is after the group `code` opens with.
fn after_group(code: &str) -> Option<&str> {
    if !code.starts_with(['(', '[', '{']) {
        return None;
    }
    let (end, _, _, _) = letters(code).find(|(at, letter, depth, is_text)| {
        *at > 0 && !is_text && *depth == 0 && matches!(letter, ')' | ']' | '}')
    })?;
    code.get(end + 1..)
}

/// `code` split at each `mark` that stands in no group and no text.
pub(crate) fn split(code: &str, mark: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let marks: Vec<usize> = letters(code)
        .filter(|(_, letter, depth, is_text)| *letter == mark && *depth == 0 && !is_text)
        .map(|(at, _, _, _)| at)
        .collect();
    for at in marks {
        out.push(code.get(start..at).unwrap_or_default());
        start = at + mark.len_utf8();
    }
    out.push(code.get(start..).unwrap_or_default());
    out
}

/// What is given in a call or declared by a macro, between its brackets: each
/// with its name, when it has one, and its value.
pub(crate) fn arguments(inside: &str) -> Vec<(Option<String>, String)> {
    split(inside, ',')
        .into_iter()
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .map(|one| match one.split_once('=') {
            Some((name, value)) if is_name(name.trim()) && !value.starts_with('=') => {
                (Some(name.trim().to_owned()), value.trim().to_owned())
            }
            _ => (None, one.to_owned()),
        })
        .collect()
}

/// Whether `text` is one name.
pub(crate) fn is_name(text: &str) -> bool {
    text.chars().all(|c| c.is_alphanumeric() || c == '_')
        && text.chars().next().is_some_and(|c| !c.is_ascii_digit())
}
