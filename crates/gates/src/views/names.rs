//! What a template names: the templates it stands in or takes in, and the names
//! it sets for its layout.

use ignibyte_views::template;
use ignibyte_views::template::Piece;
use ignibyte_views::template::Shape;

/// The name a layout is given for what it extends, and the templates it is.
const FRAME: (&str, [&str; 2]) = ("frame", ["page.document", "page.regions"]);

/// What one template says of others.
#[derive(Debug, Default)]
pub(super) struct Names {
    /// The templates it extends or includes, whose names it must give too, each
    /// with its line.
    pub(super) shares: Vec<(String, usize)>,
    /// The layout it extends, when it names one.
    pub(super) extends: Option<String>,
    /// The templates it imports macros from, each with its line.
    pub(super) imports: Vec<(String, usize)>,
    /// The names it sets, which the template it extends may read.
    pub(super) sets: Vec<String>,
}

/// What the template `source` names.
pub(super) fn names(source: &str) -> Names {
    let mut out = Names::default();
    for piece in template::pieces(source) {
        if piece.shape != Shape::Tag {
            continue;
        }
        let Piece { text, line, .. } = piece;
        let rest = || {
            let word = template::word(&text);
            let text = text.trim_start_matches(['-', '+']).trim_start();
            text.strip_prefix(word).unwrap_or_default().trim_start()
        };
        match template::word(&text) {
            word @ ("extends" | "include") => match quoted(rest()) {
                Some(name) => {
                    if word == "extends" {
                        out.extends = Some(name.clone());
                    }
                    out.shares.push((name, line));
                }
                None if rest().trim_end_matches(['-', '+', ' ']) == FRAME.0 => {
                    out.shares
                        .extend(FRAME.1.map(|name| (name.to_owned(), line)));
                }
                None => {}
            },
            "import" | "from" => {
                out.imports.extend(quoted(rest()).map(|name| (name, line)));
            }
            "set" => out.sets.extend(
                rest()
                    .split(['=', '|', '%'])
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .map(|name| name.trim_end_matches('-').trim().to_owned()),
            ),
            _ => {}
        }
    }
    out
}

/// The string `code` begins with; none when it begins with something else.
fn quoted(code: &str) -> Option<String> {
    let quote = code.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    code.get(1..)?
        .split_once(quote)
        .map(|(name, _)| name.to_owned())
}
