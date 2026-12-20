//! The addresses a template sends a form or a cancel link to, and the routes of
//! the app's surface they are held to.

use std::io::ErrorKind;
use std::path::Path;

use crate::error::Error;

/// The app's committed surface, which lists its routes.
const SURFACE: &str = "surface.jsonl";

/// What stands for a value in an address as it is read: no address has it.
const VALUE: char = '\u{0}';

/// The methods of a route that takes what a form posts.
const WRITES: [&str; 4] = ["POST", "PUT", "PATCH", "DELETE"];

/// What a request to an address does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Goes {
    /// A form posts to it.
    Write,
    /// A link opens it.
    Read,
}

/// An address read from a template, by its segments: a written one, or one
/// with a value in it, which stands for any one segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Address {
    /// Its segments, each with [`VALUE`] where a value stands.
    segments: Vec<String>,
}

impl Address {
    /// The address an expression of the template gives (`"/tasks/" ~ form.id
    /// ~ "/finish"`); none when it does not begin with a written `/`.
    pub(super) fn of_expression(expression: &str) -> Option<Self> {
        let mut text = String::new();
        for part in joined(expression.trim()) {
            match literal(part.trim()) {
                Some(written) => text.push_str(written),
                None if text.is_empty() => return None,
                None => text.push(VALUE),
            }
        }
        Self::of_text(&text)
    }

    /// The address an attribute's text gives (`/tasks/{{ row.id }}/finish`);
    /// none when it does not begin with `/`, or a statement makes it.
    pub(super) fn of_attribute(attribute: &str) -> Option<Self> {
        if attribute.contains("{%") {
            return None;
        }
        let mut text = String::new();
        let mut rest = attribute;
        while let Some(at) = rest.find("{{") {
            text.push_str(rest.get(..at)?);
            let after = rest.get(at..)?;
            let end = after.find("}}")?;
            text.push(VALUE);
            rest = after.get(end + 2..)?;
        }
        text.push_str(rest);
        Self::of_text(&text)
    }

    /// The address `text` is, with [`VALUE`] where a value stands.
    fn of_text(text: &str) -> Option<Self> {
        let path = text.strip_prefix('/')?;
        let path = path.split(['?', '#']).next().unwrap_or_default();
        let segments = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(str::to_owned)
            .collect();
        Some(Self { segments })
    }

    /// Whether the route `uri` answers it.
    fn is_answered_by(&self, uri: &str) -> bool {
        let route: Vec<&str> = uri
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        route.len() == self.segments.len()
            && self.segments.iter().zip(&route).all(|(mine, theirs)| {
                mine.contains(VALUE) || mine == theirs || theirs.starts_with('{')
            })
    }

    /// Whether one of `routes` answers it as `goes` needs.
    pub(super) fn is_routed(&self, routes: &[Route], goes: Goes) -> bool {
        routes.iter().any(|route| {
            let takes = match goes {
                Goes::Write => route
                    .methods
                    .iter()
                    .any(|method| WRITES.contains(&method.as_str())),
                Goes::Read => route.methods.iter().any(|method| method == "GET"),
            };
            takes && self.is_answered_by(&route.uri)
        })
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for segment in &self.segments {
            write!(f, "/{}", segment.replace(VALUE, "{…}"))?;
        }
        if self.segments.is_empty() {
            write!(f, "/")?;
        }
        Ok(())
    }
}

/// A route of the surface.
#[derive(Debug, Clone)]
pub(super) struct Route {
    /// Its methods: `GET`, `POST`.
    methods: Vec<String>,
    /// Its address, with `{name}` for a parameter.
    uri: String,
}

/// The routes of the app at `root`; none when it has no surface, as before its
/// first `ignibyte surface`.
///
/// # Errors
///
/// [`Error::Read`] when the surface cannot be read.
pub(super) fn routes(root: &Path) -> Result<Option<Vec<Route>>, Error> {
    let path = root.join(SURFACE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(Error::Read { path, source }),
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if entry.get("kind").and_then(serde_json::Value::as_str) != Some("route") {
            continue;
        }
        let Some(uri) = entry.get("uri").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let methods = entry
            .get("methods")
            .and_then(serde_json::Value::as_array)
            .map(|methods| {
                methods
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        out.push(Route {
            methods,
            uri: uri.to_owned(),
        });
    }
    Ok(Some(out))
}

/// The parts of `expression` joined by `~`, outside its quotes.
fn joined(expression: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut quote) = (0, None);
    for (at, letter) in expression.char_indices() {
        match (quote, letter) {
            (None, '"' | '\'') => quote = Some(letter),
            (Some(open), _) if letter == open => quote = None,
            (None, '~') => {
                parts.push(expression.get(start..at).unwrap_or_default());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(expression.get(start..).unwrap_or_default());
    parts
}

/// The text of `part` when it is one string literal, with no escape in it.
fn literal(part: &str) -> Option<&str> {
    let quote = part
        .chars()
        .next()
        .filter(|letter| matches!(letter, '"' | '\''))?;
    let inner = part.strip_prefix(quote)?.strip_suffix(quote)?;
    (!inner.contains(quote) && !inner.contains('\\')).then_some(inner)
}

/// Each form of `source` that posts, as the line its tag opens on and its
/// `action`'s text.
pub(super) fn posted(source: &str) -> Vec<(usize, String)> {
    let lower = source.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = lower.get(from..).and_then(|rest| rest.find("<form")) {
        let at = from + found;
        let end = lower
            .get(at..)
            .and_then(|rest| rest.find('>'))
            .map_or(lower.len(), |end| at + end);
        from = end;
        let (Some(tag), Some(cased)) = (lower.get(at..end), source.get(at..end)) else {
            continue;
        };
        let is_post = attribute(tag, "method").is_some_and(|method| method == "post");
        let action = attribute(tag, "action").and_then(|_| attribute(cased, "action"));
        if let (true, Some(action)) = (is_post, action) {
            let line = source
                .get(..at)
                .map_or(1, |before| before.matches('\n').count() + 1);
            out.push((line, action.to_owned()));
        }
    }
    out
}

/// The value of the attribute `name` of the tag `tag`, in double quotes.
fn attribute<'tag>(tag: &'tag str, name: &str) -> Option<&'tag str> {
    let opened = format!(" {name}=\"");
    let at = tag.find(&opened)? + opened.len();
    let rest = tag.get(at..)?;
    rest.get(..rest.find('"')?)
}
