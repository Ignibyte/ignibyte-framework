//! What a migration does to one table, as far as its text says so: it makes the table,
//! frees its name, or names it in a way that this does not read.
//!
//! Only the schema's own calls are read, `create`, `table`, `drop`, `drop_if_exists` and
//! `rename`, with the table's name written out as a plain text. Any other mention of the
//! name in the code is [`Act::Unclear`]: in SQL, in a constant, or in a call that a
//! condition may leave out. A comment is no mention. What the text does not show is not
//! seen: a name put together as the migration runs, a call that a `return` before it
//! leaves out, and what was done to a database by hand.

use std::iter::Peekable;

use proc_macro2::Delimiter;
use proc_macro2::Group;
use proc_macro2::TokenStream;
use proc_macro2::TokenTree;

/// The words after which a block may be left out, or run more than once.
const CONDITIONS: [&str; 6] = ["else", "for", "if", "loop", "match", "while"];

/// One thing a migration does to a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// It creates the table.
    Created,
    /// It gives another table the name.
    Renamed,
    /// It drops the table, or gives it another name.
    Freed,
    /// It names the table, and what it does to it is not known.
    Unclear,
}

/// What the migration `text` does to `table`, in the order it is written in; nothing for
/// one that leaves it as it is.
pub(crate) fn acts(text: &str, table: &str) -> Vec<Act> {
    if !names(text, table) {
        return Vec::new();
    }
    let mut out = Vec::new();
    match text.parse::<TokenStream>() {
        Ok(code) => read(code, table, /* is_sure */ true, &mut out),
        Err(_) => out.push(Act::Unclear),
    }
    out
}

/// Adds to `out` what `code` does to `table`. `is_sure` is false in a block that a
/// condition may leave out.
fn read(code: TokenStream, table: &str, is_sure: bool, out: &mut Vec<Act>) {
    let mut tokens = code.into_iter().peekable();
    let mut is_conditional = false;
    let mut called = None;
    while let Some(token) = tokens.next() {
        let method = called.take();
        match token {
            TokenTree::Punct(mark) if mark.as_char() == '#' => skip_doc(&mut tokens),
            TokenTree::Punct(mark) if mark.as_char() == '.' => {
                if let Some(TokenTree::Ident(name)) = tokens.peek() {
                    called = Some(name.to_string());
                    tokens.next();
                }
            }
            TokenTree::Punct(_) => {}
            TokenTree::Ident(word) => {
                is_conditional |= CONDITIONS.iter().any(|condition| word == condition);
            }
            TokenTree::Literal(literal) => {
                if names(&literal.to_string(), table) {
                    out.push(Act::Unclear);
                }
            }
            TokenTree::Group(group) => {
                let is_block = group.delimiter() == Delimiter::Brace;
                match method {
                    Some(method) if !is_block => call(&method, &group, table, is_sure, out),
                    _ => read(group.stream(), table, is_sure && !is_conditional, out),
                }
                is_conditional &= !is_block;
            }
        }
    }
}

/// Adds to `out` what the call of `method` with the arguments `given` does to `table`.
fn call(method: &str, given: &Group, table: &str, is_sure: bool, out: &mut Vec<Act>) {
    let mut arguments: Vec<TokenStream> = vec![TokenStream::new()];
    for token in given.stream() {
        match token {
            TokenTree::Punct(mark) if mark.as_char() == ',' => arguments.push(TokenStream::new()),
            token => {
                if let Some(last) = arguments.last_mut() {
                    last.extend([token]);
                }
            }
        }
    }
    let wanted = format!("{table:?}");
    for (place, argument) in arguments.into_iter().enumerate() {
        let act = match (method, place) {
            _ if argument.to_string() != wanted => None,
            ("create", 0) => Some(Some(Act::Created)),
            ("table", 0) => Some(None),
            ("drop" | "drop_if_exists" | "rename", 0) => Some(Some(Act::Freed)),
            ("rename", 1) => Some(Some(Act::Renamed)),
            _ => None,
        };
        match act {
            Some(act) => out.extend(act.map(|act| if is_sure { act } else { Act::Unclear })),
            None => read(argument, table, is_sure, out),
        }
    }
}

/// Goes past the comment for a reader that `tokens` is at, after its `#`.
fn skip_doc(tokens: &mut Peekable<impl Iterator<Item = TokenTree>>) {
    if matches!(tokens.peek(), Some(TokenTree::Punct(mark)) if mark.as_char() == '!') {
        tokens.next();
    }
    let is_doc = matches!(tokens.peek(), Some(TokenTree::Group(group))
        if matches!(group.stream().into_iter().next(), Some(TokenTree::Ident(word)) if word == "doc"));
    if is_doc {
        tokens.next();
    }
}

/// Whether `text` has `table` as a whole word.
fn names(text: &str, table: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(table).any(|(at, found)| {
        let before = text.get(..at).and_then(|start| start.chars().next_back());
        let after = text
            .get(at + found.len()..)
            .and_then(|end| end.chars().next());
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    })
}
