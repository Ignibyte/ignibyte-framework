//! The detector's entry: one walk of the app's and its modules' Rust.

use std::path::Path;

use proc_macro2::Delimiter;
use proc_macro2::Group;
use proc_macro2::TokenStream;
use proc_macro2::TokenTree;

use super::finding::Finding;
use super::finding::Rule;
use crate::error::Error;
use crate::files;

/// Laravel's ways to reach a table by its text, and to hold the connection
/// that can, each under `db`.
const RAW: [&str; 18] = [
    "*",
    "AssertSqlSafe",
    "Builder",
    "Connection",
    "DatabaseManager",
    "Query",
    "Raw",
    "Sql",
    "SqlSafeStr",
    "SqlStr",
    "begin",
    "connection",
    "default_connection",
    "manager",
    "query",
    "raw",
    "table",
    "using_connection",
];

/// The words SQL starts with, in a literal given to a transaction's
/// `.query(…)`.
const SQL: [&str; 9] = [
    "alter", "create", "delete", "drop", "insert", "select", "truncate", "update", "with",
];

/// Those of [`RAW`] that are macros, so no other name is written so.
const MACROS: [&str; 2] = ["query", "raw"];

/// Judges every `.rs` file under `src/` and `modules/*/src/` of the app at
/// `root` and answers the findings in path and line order. An empty answer
/// is a pass.
///
/// # Errors
///
/// [`Error::Read`] when a folder or file cannot be read, and
/// [`Error::Parse`] when a `.rs` file does not lex.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    let modules = files::modules(root)?;
    let mut findings = Vec::new();
    for path in files::sources(root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let own = files::module(relative);
        let others: Vec<&str> = modules
            .iter()
            .map(String::as_str)
            .filter(|module| Some(*module) != own)
            .collect();
        let mut named = Vec::new();
        walk(files::tokens(&path)?, &others, Place::Code, &mut named);
        findings.extend(named.into_iter().map(|(line, rule, named)| Finding {
            path: relative.to_path_buf(),
            line,
            rule,
            named,
        }));
    }
    findings.sort();
    findings.dedup();
    Ok(findings)
}

/// Where a walk is: in a `use`, `as` gives a name; elsewhere it casts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Between `use` and its `;`.
    Use,
    /// Anywhere else.
    Code,
}

/// Collects into `out` each line of `stream` that breaks a rule, with the
/// rule and what it names. `others` are the modules whose models are not
/// this file's.
fn walk(
    stream: TokenStream,
    others: &[&str],
    mut place: Place,
    out: &mut Vec<(usize, Rule, String)>,
) {
    let trees: Vec<TokenTree> = stream.into_iter().collect();
    for (at, tree) in trees.iter().enumerate() {
        let rest = trees.get(at + 1..).unwrap_or_default();
        match tree {
            TokenTree::Group(group) => walk(group.stream(), others, place, out),
            TokenTree::Ident(ident) => {
                let (name, line) = (ident.to_string(), ident.span().start().line);
                let renamed = place == Place::Use
                    && matches!(rest.first(), Some(TokenTree::Ident(word)) if word == "as");
                if name == "use" {
                    place = Place::Use;
                }
                if name == "query" && is(before(&trees, at), '.') && is_sql(rest.first()) {
                    out.push((line, Rule::Raw, ".query(<SQL>)".to_owned()));
                }
                if MACROS.contains(&name.as_str()) && is(rest.first(), '!') {
                    out.push((line, Rule::Raw, format!("db::{name}!")));
                }
                if name == "db" {
                    if renamed {
                        out.push((line, Rule::Raw, "db as".to_owned()));
                    }
                    for (line, found) in after(rest) {
                        // A macro's call is named by its own `!` above.
                        let called = MACROS.contains(&found.as_str()) && is(rest.get(3), '!');
                        if RAW.contains(&found.as_str()) && !called {
                            out.push((line, Rule::Raw, format!("db::{found}")));
                        }
                    }
                }
                if others.contains(&name.as_str()) {
                    for (line, found) in after(rest) {
                        if matches!(found.as_str(), "models" | "*" | "self") {
                            out.push((line, Rule::Foreign, format!("{name}::{found}")));
                        }
                    }
                    if renamed {
                        out.push((line, Rule::Foreign, format!("{name} as")));
                    }
                }
            }
            TokenTree::Punct(punct) if punct.as_char() == ';' => place = Place::Code,
            TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
    }
}

/// The token before the one at `at`.
fn before(trees: &[TokenTree], at: usize) -> Option<&TokenTree> {
    at.checked_sub(1).and_then(|at| trees.get(at))
}

/// Whether `tree` is a call's arguments whose first is a literal of SQL.
fn is_sql(tree: Option<&TokenTree>) -> bool {
    let Some(TokenTree::Group(group)) = tree else {
        return false;
    };
    let Some(TokenTree::Literal(literal)) = group.stream().into_iter().next() else {
        return false;
    };
    let text = literal.to_string().to_lowercase();
    text.trim_start_matches(|c: char| c == 'r' || !c.is_ascii_alphabetic())
        .split_once(char::is_whitespace)
        .is_some_and(|(word, _)| SQL.contains(&word))
}

/// The names a path goes on with after its segment, each with its line,
/// given the tokens `rest` after the segment: the next segment, `*` for a
/// glob, or each first segment in a `use`'s braces. None when no `::`
/// follows.
fn after(rest: &[TokenTree]) -> Vec<(usize, String)> {
    if !(is(rest.first(), ':') && is(rest.get(1), ':')) {
        return Vec::new();
    }
    match rest.get(2) {
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => listed(group),
        Some(tree) => segment(tree).into_iter().collect(),
        None => Vec::new(),
    }
}

/// The first segment of each path in a `use`'s braces.
fn listed(group: &Group) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut first = true;
    for tree in group.stream() {
        if first {
            out.extend(segment(&tree));
        }
        first = is(Some(&tree), ',');
    }
    out
}

/// A path's segment, or the `*` of a glob, with its line.
fn segment(tree: &TokenTree) -> Option<(usize, String)> {
    let line = tree.span().start().line;
    match tree {
        TokenTree::Ident(ident) => Some((line, ident.to_string())),
        TokenTree::Punct(punct) if punct.as_char() == '*' => Some((line, "*".to_owned())),
        TokenTree::Punct(_) | TokenTree::Group(_) | TokenTree::Literal(_) => None,
    }
}

/// Whether `tree` is the punctuation `mark`.
fn is(tree: Option<&TokenTree>, mark: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == mark)
}
