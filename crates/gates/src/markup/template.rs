//! What a template may not do with a value (`safe`, `bare`, `expression`).

use ignibyte_views::template;
use ignibyte_views::template::Place;
use ignibyte_views::template::Print;
use ignibyte_views::template::Quote;
use ignibyte_views::template::Shape;
use proc_macro2::TokenStream;
use proc_macro2::TokenTree;

use super::finding::Rule;

/// The attribute that gives a component its data, and takes a whole value
/// encoded as JSON.
const DATA: &str = "data-signals";

/// What the names of the attributes start with whose values Tessera runs as
/// expressions.
const EXPRESSIONS: [&str; 13] = [
    "data-attr",
    "data-bind",
    "data-class",
    "data-computed",
    "data-effect",
    "data-indicator",
    "data-init",
    "data-on",
    "data-ref",
    "data-show",
    DATA,
    "data-style",
    "data-text",
];

/// The filters that leave a quote as it is.
const ENCODERS: [&str; 2] = ["js", "tojson"];

/// What makes markup of a text in Rust, by the name each call ends in.
const UNESCAPED: [&str; 3] = ["Html::raw", "with_html", "from_safe_string"];

/// Each place in `stream` that makes markup of a text, by its line and the name.
pub(super) fn unescaped(stream: TokenStream) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let mut before = String::new();
    for tree in stream {
        match tree {
            TokenTree::Group(group) => {
                out.extend(unescaped(group.stream()));
                before.clear();
            }
            TokenTree::Ident(ident) => {
                let line = ident.span().start().line;
                before.push_str(&ident.to_string());
                out.extend(
                    UNESCAPED
                        .into_iter()
                        .filter(|name| before == *name || before.ends_with(&format!("::{name}")))
                        .map(|name| (line, name)),
                );
            }
            TokenTree::Punct(punct) if punct.as_char() == ':' => before.push(':'),
            TokenTree::Punct(_) | TokenTree::Literal(_) => before.clear(),
        }
    }
    out
}

/// Each line of the template `source` that breaks a rule, with the rule and what
/// was found.
pub(super) fn judge(source: &str) -> Vec<(usize, Rule, String)> {
    let mut out: Vec<(usize, Rule, String)> = template::pieces(source)
        .iter()
        .filter(|piece| matches!(piece.shape, Shape::Print | Shape::Tag))
        .filter(|piece| {
            let code = unquoted(&piece.text);
            let word = template::word(&code);
            filters(&code).any(|name| name == "safe")
                || word == "autoescape"
                || (word == "filter" && code.split_whitespace().any(|part| part == "safe"))
        })
        .map(|piece| {
            let message = "a value is printed as markup, unescaped".to_owned();
            (piece.line, Rule::Safe, message)
        })
        .collect();
    out.extend(
        template::prints(source)
            .into_iter()
            .filter_map(|print| placed(&print).map(|(rule, what)| (print.line, rule, what))),
    );
    out
}

/// What is wrong with where `print` stands; none when nothing is.
fn placed(print: &Print) -> Option<(Rule, String)> {
    let is_encoded = || filters(&unquoted(&print.code)).any(|name| ENCODERS.contains(&name));
    match &print.place {
        Place::Words => None,
        Place::Code => Some((
            Rule::Expression,
            "a value is printed in a script or a stylesheet".to_owned(),
        )),
        Place::Tag => Some((
            Rule::Bare,
            "a value is printed in a tag, where an attribute's name is".to_owned(),
        )),
        Place::Value {
            name,
            quote: Quote::None,
            ..
        } => Some((
            Rule::Bare,
            format!("`{name}` has no quotes around its value"),
        )),
        Place::Value {
            name,
            quote,
            is_whole,
        } => {
            let is_data = name == DATA && *is_whole && *quote == Quote::Single && is_encoded();
            let is_run =
                name.starts_with("on") || EXPRESSIONS.iter().any(|one| name.starts_with(one));
            if is_run && !is_data {
                return Some((
                    Rule::Expression,
                    format!("a value is printed in `{name}`, which is run"),
                ));
            }
            (*quote == Quote::Double && is_encoded()).then(|| {
                let message = format!("JSON in `{name}`, whose double quotes it would end");
                (Rule::Bare, message)
            })
        }
    }
}

/// The names of the filters `code`, which has no strings, is put through.
fn filters(code: &str) -> impl Iterator<Item = &str> {
    code.split('|').skip(1).map(|filter| {
        filter
            .trim_start()
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .next()
            .unwrap_or_default()
    })
}

/// `code` with the text of each string taken out.
fn unquoted(code: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut is_escaped = false;
    for letter in code.chars() {
        match quote {
            Some(_) if is_escaped => is_escaped = false,
            Some(_) if letter == '\\' => is_escaped = true,
            Some(open) if letter == open => quote = None,
            Some(_) => {}
            None if matches!(letter, '"' | '\'') => quote = Some(letter),
            None => out.push(letter),
        }
    }
    out
}
