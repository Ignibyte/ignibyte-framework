//! Whether a scenario's spec proves anything, as far as its text says: its
//! steps are written, and its outcome expects something.

use std::iter::Peekable;
use std::str::Chars;

/// What checks a thing in a browser.
const EXPECT: &str = "expect";

/// What a function of TypeScript begins with.
const FUNCTION: &str = "function ";

/// What a name that stays begins with.
const CONSTANT: &str = "const ";

/// The words a value may follow, so that a `/` after one begins a regular
/// expression; after any other word, or a number, it divides.
const BEFORE_A_VALUE: [&str; 10] = [
    "return", "typeof", "await", "case", "in", "of", "new", "delete", "void", "yield",
];

/// What a spec whose code is `code` lacks as the proof of the scenario `id`;
/// none when it lacks nothing that can be read. `shared` is the code of the
/// functions the scenarios share.
pub(crate) fn lacks(code: &str, shared: &str, id: &str) -> Option<String> {
    let outcome = code.rsplit_once("outcome:[").map(|(_, after)| after);
    if !code.contains(&format!("scenario('{id}',")) {
        Some(format!("it does not call `scenario('{id}', …)`"))
    } else if code.contains(",unwritten") {
        Some("a step is not written; say what it does in place of `unwritten`".to_owned())
    } else if code.contains("=>{}") {
        Some("a step does nothing".to_owned())
    } else if !outcome.is_some_and(|after| expects(after, &helpers(&[code, shared]))) {
        Some(
            "its outcome expects nothing; check it with `expect`, there or in a function it calls"
                .to_owned(),
        )
    } else {
        None
    }
}

/// `text`, TypeScript, without its comments and the white space outside its
/// strings, but for one space between two words. A regular expression is
/// written `/regex/` with its flags, so that nothing in it is read as a string
/// or a block.
pub(crate) fn code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    // The mark that closes the string being read.
    let mut within: Option<char> = None;
    // Whether white space stood before what is read next.
    let mut is_apart = false;
    while let Some(c) = rest.next() {
        match within {
            Some(mark) => {
                out.push(c);
                if c == '\\' {
                    out.extend(rest.next());
                } else if c == mark {
                    within = None;
                }
            }
            None if c == '/' && rest.peek() == Some(&'/') => {
                while rest.next_if(|c| *c != '\n').is_some() {}
            }
            None if c == '/' && rest.peek() == Some(&'*') => {
                let mut last = ' ';
                for c in rest.by_ref().skip(1) {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            None if c == '/' && is_value_next(&out) => {
                is_apart = false;
                regex(&mut rest, &mut out);
            }
            None => {
                if matches!(c, '\'' | '"' | '`') {
                    within = Some(c);
                }
                if c.is_whitespace() {
                    is_apart = true;
                } else {
                    if is_apart && is_word(c) && out.ends_with(is_word) {
                        out.push(' ');
                    }
                    is_apart = false;
                    out.push(c);
                }
            }
        }
    }
    out
}

/// The functions of `codes` that expect something, in their own body or by
/// another they call.
fn helpers<'code>(codes: &[&'code str]) -> Vec<&'code str> {
    let all: Vec<(&str, &str)> = codes.iter().flat_map(|code| functions(code)).collect();
    let mut out: Vec<&str> = Vec::new();
    loop {
        let more: Vec<&str> = all
            .iter()
            .filter(|(name, body)| !out.contains(name) && expects(body, &out))
            .map(|(name, _)| *name)
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

/// Whether `code` calls `expect`, or one of `helpers`.
fn expects(code: &str, helpers: &[&str]) -> bool {
    calls(code, EXPECT) || helpers.iter().any(|name| calls(code, name))
}

/// Whether `code` calls the function `name`.
fn calls(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        let (before, rest) = code.split_at(at);
        let after = rest.strip_prefix(name).unwrap_or_default();
        !before.ends_with(is_word) && after.starts_with('(')
    })
}

/// Each function `code` declares by name, with its body: one written with
/// `function`, and an arrow a `const` holds.
fn functions(code: &str) -> Vec<(&str, &str)> {
    let declared = after(code, FUNCTION).filter_map(|rest| {
        let at = rest.find(['(', '<'])?;
        let (name, rest) = rest.split_at(at);
        let (_, rest) = enclosed(rest.get(rest.find('(')?..)?, '(', ')')?;
        Some((name, block(rest)?))
    });
    let arrows = after(code, CONSTANT).filter_map(|rest| {
        let (name, rest) = rest.split_once('=')?;
        let rest = rest.strip_prefix("async").unwrap_or(rest);
        let (_, rest) = enclosed(rest, '(', ')')?;
        let (_, body) = rest.split_once("=>")?;
        let is_block = body.starts_with('{');
        let body = if is_block {
            block(body)?
        } else {
            body.split(';').next()?
        };
        Some((name, body))
    });
    declared
        .chain(arrows)
        .filter(|(name, _)| !name.is_empty() && name.chars().all(is_word))
        .collect()
}

/// What follows each `word` of `code`.
fn after<'code>(code: &'code str, word: &'static str) -> impl Iterator<Item = &'code str> {
    code.match_indices(word)
        .filter_map(move |(at, _)| code.get(at + word.len()..))
}

/// The first block of `text`, from its brace to the one that closes it.
fn block(text: &str) -> Option<&str> {
    let (body, _) = enclosed(text.get(text.find('{')?..)?, '{', '}')?;
    Some(body)
}

/// `text`, which begins with `open`, up to the `close` that belongs to it, and
/// what follows; none when there is none.
fn enclosed(text: &str, open: char, close: char) -> Option<(&str, &str)> {
    let mut depth = 0_usize;
    let mut within: Option<char> = None;
    let mut is_escaped = false;
    for (at, c) in text.char_indices() {
        match within {
            Some(_) if is_escaped => is_escaped = false,
            Some(_) if c == '\\' => is_escaped = true,
            Some(mark) if c == mark => within = None,
            None if matches!(c, '\'' | '"' | '`') => within = Some(c),
            None if c == open => depth += 1,
            None if c == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return text.split_at_checked(at + c.len_utf8());
                }
            }
            Some(_) | None => {}
        }
    }
    None
}

/// Whether what `out` ends with may be followed by a value, as at its start,
/// after an operator, an opening bracket or a separator, or after one of
/// [`BEFORE_A_VALUE`]: where a `/` begins a regular expression.
fn is_value_next(out: &str) -> bool {
    let Some(last) = out.chars().next_back() else {
        return true;
    };
    if is_word(last) {
        let word = out.rsplit(|c: char| !is_word(c)).next().unwrap_or_default();
        return BEFORE_A_VALUE.contains(&word);
    }
    matches!(
        last,
        '(' | ','
            | '='
            | ':'
            | '['
            | '!'
            | '&'
            | '|'
            | '?'
            | '{'
            | ';'
            | '+'
            | '-'
            | '*'
            | '%'
            | '<'
            | '>'
            | '~'
            | '^'
    )
}

/// Reads a regular expression from `rest`, past the `/` that began it, to the
/// `/` that ends it outside a class, and its flags; writes it to `out` as
/// `/regex/` with the flags. One never spans a line, so a line's end ends it.
fn regex(rest: &mut Peekable<Chars<'_>>, out: &mut String) {
    let mut is_class = false;
    while let Some(c) = rest.next() {
        match c {
            '\\' => {
                rest.next();
            }
            '[' => is_class = true,
            ']' => is_class = false,
            '/' if !is_class => break,
            '\n' => break,
            _ => {}
        }
    }
    out.push_str("/regex/");
    while let Some(flag) = rest.next_if(char::is_ascii_alphabetic) {
        out.push(flag);
    }
}

/// Whether `c` may stand in a name.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}
