//! The walk over an app's `.rs` file: every token, macro bodies and
//! attributes included, so a literal inside `format!` is seen too.

use proc_macro2::Delimiter;
use proc_macro2::Group;
use proc_macro2::TokenStream;
use proc_macro2::TokenTree;
use syn::Lit;

/// A string literal's value, with its line.
#[derive(Debug)]
pub(super) struct Literal {
    /// The value, decoded: escapes read, and a byte or C string as UTF-8
    /// (lossy).
    pub(super) value: String,
    /// Its line, from 1.
    pub(super) line: usize,
}

/// What one walk of a file collects.
#[derive(Debug, Default)]
pub(super) struct Strings {
    /// Every string literal outside a doc attribute.
    pub(super) literals: Vec<Literal>,
}

impl Strings {
    /// Walks `stream` once. A `#[doc …]` or `#![doc …]` group (a doc
    /// comment) is skipped: it describes markup and is never output.
    pub(super) fn of(stream: TokenStream) -> Self {
        let mut strings = Self::default();
        strings.walk(stream);
        strings
    }

    fn walk(&mut self, stream: TokenStream) {
        // Whether the tokens before were `#` or `#!`: a bracket group after
        // them is an attribute.
        let mut attribute = false;
        for tree in stream {
            match tree {
                TokenTree::Punct(punct) => {
                    attribute = punct.as_char() == '#' || (attribute && punct.as_char() == '!');
                }
                TokenTree::Group(group) => {
                    let name = (attribute && group.delimiter() == Delimiter::Bracket)
                        .then(|| first_name(&group))
                        .flatten();
                    attribute = false;
                    if name.as_deref() != Some("doc") {
                        self.walk(group.stream());
                    }
                }
                TokenTree::Literal(literal) => {
                    attribute = false;
                    let line = literal.span().start().line;
                    if let Some(value) = text(Lit::new(literal)) {
                        self.literals.push(Literal { value, line });
                    }
                }
                TokenTree::Ident(_) => attribute = false,
            }
        }
    }
}

/// The name an attribute group starts with: `doc` in `[doc = "…"]`.
fn first_name(group: &Group) -> Option<String> {
    match group.stream().into_iter().next()? {
        TokenTree::Ident(ident) => Some(ident.to_string()),
        TokenTree::Group(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
    }
}

/// The text of a string literal: a plain or raw string, a byte string or a
/// C string. Any other literal holds none.
fn text(literal: Lit) -> Option<String> {
    match literal {
        Lit::Str(string) => Some(string.value()),
        Lit::ByteStr(bytes) => Some(String::from_utf8_lossy(&bytes.value()).into_owned()),
        Lit::CStr(string) => Some(string.value().to_string_lossy().into_owned()),
        _ => None,
    }
}
