//! The walk over an app's `.rs` file for the marks Laravel Rust puts on a
//! capability, and for its functions. It reads tokens, so what a macro's
//! body holds is seen too.

use proc_macro2::Delimiter;
use proc_macro2::Group;
use proc_macro2::TokenStream;
use proc_macro2::TokenTree;

/// An attribute's last path segment, and the capability it marks.
const ATTRIBUTES: [(&str, &str); 17] = [
    ("bind", "service"),
    ("command", "command"),
    ("event", "event"),
    ("factory", "factory"),
    ("input", "input"),
    ("job", "job"),
    ("listener", "listener"),
    ("mailable", "mailable"),
    ("middleware", "middleware"),
    ("model", "model"),
    ("notification", "notification"),
    ("policy", "policy"),
    ("query", "input"),
    ("seeder", "seeder"),
    ("singleton", "service"),
    ("tasks", "schedule"),
    ("workflow", "workflow"),
];

/// A derive, and the capability it marks.
const DERIVES: [(&str, &str); 3] = [
    ("Event", "event"),
    ("Mailable", "mailable"),
    ("Queueable", "job"),
];

/// A trait's last path segment, and the capability an impl of it marks.
const IMPLS: [(&str, &str); 2] = [
    ("Middleware", "middleware"),
    ("ServiceProvider", "provider"),
];

/// The method that registers services by hand, in `src/app.rs`.
const SERVICES: &str = "with_services";

/// A capability's mark in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Mark {
    /// The capability.
    pub(super) name: &'static str,
    /// Its line, from 1.
    pub(super) line: usize,
}

/// What one walk of a file collects.
#[derive(Debug, Default)]
pub(super) struct Found {
    /// Every mark, in file order.
    pub(super) marks: Vec<Mark>,
    /// Every function's name with its line, in file order.
    pub(super) functions: Vec<(String, usize)>,
}

impl Found {
    /// Walks `stream` once.
    pub(super) fn of(stream: TokenStream) -> Self {
        let mut found = Self::default();
        found.walk(stream);
        found
    }

    fn walk(&mut self, stream: TokenStream) {
        let trees: Vec<TokenTree> = stream.into_iter().collect();
        // Whether the tokens before were `#` or `#!`: a bracket group
        // after them is an attribute.
        let mut attribute = false;
        // Whether the token before was a `.`: a name after it is a method.
        let mut dot = false;
        for (at, tree) in trees.iter().enumerate() {
            let method = std::mem::replace(
                &mut dot,
                matches!(tree, TokenTree::Punct(punct) if punct.as_char() == '.'),
            );
            match tree {
                TokenTree::Punct(punct) => {
                    attribute = punct.as_char() == '#' || (attribute && punct.as_char() == '!');
                }
                TokenTree::Group(group) => {
                    if attribute && group.delimiter() == Delimiter::Bracket {
                        self.attribute(group);
                    } else {
                        self.walk(group.stream());
                    }
                    attribute = false;
                }
                TokenTree::Ident(ident) => {
                    attribute = false;
                    let line = ident.span().start().line;
                    let rest = trees.get(at + 1..).unwrap_or_default();
                    if ident == "fn" {
                        if let Some(TokenTree::Ident(name)) = rest.first() {
                            self.functions.push((name.to_string(), line));
                        }
                    } else if method && ident == SERVICES {
                        self.marks.push(Mark {
                            name: "service",
                            line,
                        });
                    } else if ident == "impl"
                        && let Some(name) = implemented(rest)
                        && let Some((_, mark)) = IMPLS.iter().find(|(of, _)| *of == name)
                    {
                        self.marks.push(Mark { name: mark, line });
                    }
                }
                TokenTree::Literal(_) => attribute = false,
            }
        }
    }

    /// Reads one attribute's group: `[model(table = "notes")]`,
    /// `[laravel::input]`, `[derive(Clone, Event)]`.
    fn attribute(&mut self, group: &Group) {
        self.attributed(group.stream(), group.span().start().line);
    }

    /// Reads one attribute's tokens, at `line`. A `cfg_attr` holds others,
    /// after its condition.
    fn attributed(&mut self, stream: TokenStream, line: usize) {
        let mut name = String::new();
        let mut arguments = None;
        for tree in stream {
            match tree {
                TokenTree::Ident(ident) => name = ident.to_string(),
                TokenTree::Punct(punct) if punct.as_char() == ':' => {}
                TokenTree::Group(inner) => {
                    arguments = Some(inner.stream());
                    break;
                }
                TokenTree::Punct(_) | TokenTree::Literal(_) => break,
            }
        }
        if name == "cfg_attr" {
            let trees: Vec<TokenTree> = arguments.unwrap_or_default().into_iter().collect();
            let comma = |tree: &TokenTree| matches!(tree, TokenTree::Punct(punct) if punct.as_char() == ',');
            for held in trees.split(comma).skip(1) {
                self.attributed(held.iter().cloned().collect(), line);
            }
        } else if name == "derive" {
            for tree in arguments.unwrap_or_default() {
                if let TokenTree::Ident(ident) = tree
                    && let Some((_, mark)) = DERIVES.iter().find(|(of, _)| ident == of)
                {
                    self.marks.push(Mark { name: mark, line });
                }
            }
        } else if let Some((_, mark)) = ATTRIBUTES.iter().find(|(of, _)| *of == name) {
            self.marks.push(Mark { name: mark, line });
        }
    }
}

/// The trait an `impl` whose tokens after the keyword are `rest`
/// implements: its path's last segment, the name before `for` outside any
/// `<…>`. None for an inherent impl, and for `impl Trait` in a signature.
fn implemented(rest: &[TokenTree]) -> Option<String> {
    let mut depth = 0_usize;
    let mut last = None;
    let mut arrow = false;
    for tree in rest {
        match tree {
            TokenTree::Punct(punct) => {
                match punct.as_char() {
                    '<' => depth += 1,
                    // The `>` of `->` closes nothing.
                    '>' if !arrow => depth = depth.saturating_sub(1),
                    ';' => return None,
                    _ => {}
                }
                arrow = punct.as_char() == '-';
            }
            TokenTree::Ident(ident) if depth == 0 => {
                arrow = false;
                if ident == "for" {
                    return last;
                }
                last = Some(ident.to_string());
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => return None,
            TokenTree::Ident(_) | TokenTree::Group(_) | TokenTree::Literal(_) => arrow = false,
        }
    }
    None
}
