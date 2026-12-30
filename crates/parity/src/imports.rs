//! What a TypeScript file imports, read from its text and never run.
//!
//! The reader knows comments, strings, templates and regular expressions, so an import
//! in one is none. An import it cannot follow for certain is refused, never passed over.

use std::iter::Peekable;
use std::str::Chars;

/// One import of a file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Import {
    /// Its line, from 1.
    pub(crate) line: usize,
    /// What it names, as `./shared` or `node:net`.
    pub(crate) named: String,
}

/// An import whose file cannot be told from the text.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unsupported {
    /// Its line, from 1.
    pub(crate) line: usize,
    /// How it is written.
    pub(crate) form: &'static str,
}

/// A piece of a file that is no comment.
#[derive(Debug, PartialEq, Eq)]
enum Token {
    /// A name or a keyword.
    Word(String),
    /// A string in quotes, as it is written between them.
    Text(String),
    /// A template or a regular expression.
    Other,
    /// Any other character.
    Mark(char),
}

/// What a `/` that begins no comment may be.
enum Slash {
    /// The begin of a regular expression.
    Pattern,
    /// A division.
    Divides,
    /// One or the other, which only the whole grammar tells.
    Either,
}

/// What is said of a string, a template, a comment or a pattern that does not end.
const ENDLESS: &str = "a string, template, comment or pattern with no end";

/// The keywords that a value follows.
const BEFORE_VALUE: [&str; 14] = [
    "await",
    "case",
    "delete",
    "do",
    "else",
    "extends",
    "in",
    "instanceof",
    "of",
    "return",
    "throw",
    "typeof",
    "void",
    "yield",
];

/// Every import of `text`, a re-export among them, in its order.
pub(crate) fn read(text: &str) -> Result<Vec<Import>, Unsupported> {
    let tokens = Reader::new(text).tokens()?;
    let mut imports = Vec::new();
    let numbered = tokens.iter().enumerate();
    for (at, (line, token)) in numbered {
        let Token::Word(word) = token else {
            continue;
        };
        let after = tokens.get(at + 1..).unwrap_or_default();
        let refused = |form| Unsupported { line: *line, form };
        let named = match (word.as_str(), after.first().map(|(_, token)| token)) {
            ("import", Some(Token::Mark('('))) => return Err(refused("import(…)")),
            ("import", Some(Token::Mark('.'))) => return Err(refused("import.meta")),
            // By any name it is given a file is brought in unseen, so the word is enough.
            ("require" | "createRequire", _) => return Err(refused("require")),
            ("import", Some(Token::Text(named))) => named,
            ("import", _) => {
                source(after).ok_or_else(|| refused("an import that names no file in quotes"))?
            }
            ("export", Some(_)) if is_list(after) => match source(after) {
                Some(named) => named,
                None => continue,
            },
            _ => continue,
        };
        if named.contains('\\') || named.starts_with('/') {
            return Err(refused("a path with an escape, or from the root"));
        }
        imports.push(Import {
            line: *line,
            named: named.clone(),
        });
    }
    Ok(imports)
}

/// Whether what follows `export` is a list or a star, with or without `type`.
fn is_list(after: &[(usize, Token)]) -> bool {
    let mut marks = after
        .iter()
        .map(|(_, token)| token)
        .skip_while(|token| **token == Token::Word("type".to_owned()));
    matches!(marks.next(), Some(Token::Mark('{' | '*')))
}

/// The string after the first `from` that `after` has before the statement can have ended.
/// With no semicolon it may be the next statement's: that one is an import too, so a file
/// may be named twice and is never missed.
fn source(after: &[(usize, Token)]) -> Option<&String> {
    let numbered = after.iter().enumerate();
    for (at, (_, token)) in numbered {
        match token {
            Token::Word(word) if word == "from" => {
                if let Some((_, Token::Text(named))) = after.get(at + 1) {
                    return Some(named);
                }
            }
            // A name may stand in quotes, as in `{ 'a-b' as c }`.
            Token::Word(_) | Token::Text(_) | Token::Mark('{' | '}' | ',' | '*') => {}
            Token::Mark(_) | Token::Other => return None,
        }
    }
    None
}

/// The text of a file, taken piece by piece.
struct Reader<'text> {
    /// What is left of it.
    rest: Peekable<Chars<'text>>,
    /// The line it is at.
    line: usize,
    /// The first place whose meaning is not certain.
    unclear: Option<Unsupported>,
}

impl<'text> Reader<'text> {
    /// A reader at the start of `text`.
    fn new(text: &'text str) -> Self {
        Self {
            rest: text.chars().peekable(),
            line: 1,
            unclear: None,
        }
    }

    /// Every token, with its line. A text that may be read in two ways may hide an import
    /// in one of them, so it is refused.
    fn tokens(mut self) -> Result<Vec<(usize, Token)>, Unsupported> {
        let mut tokens = Vec::new();
        self.until(None, &mut tokens);
        match self.unclear {
            Some(place) => Err(place),
            None => Ok(tokens),
        }
    }

    /// Keeps the first place whose meaning is not certain.
    fn unclear(&mut self, line: usize, form: &'static str) {
        self.unclear.get_or_insert(Unsupported { line, form });
    }

    /// Whether the rest of the line has a second `/` and a quote. Only then does it matter
    /// which of the two a `/` is.
    fn is_quoting(&self) -> bool {
        let line: String = self
            .rest
            .clone()
            .take_while(|one| !is_break(*one))
            .collect();
        line.contains('/') && line.contains(['\'', '"', '`'])
    }

    /// Reads tokens to the end, or to the `}` that closes `open` ones of a template.
    fn until(&mut self, end: Option<char>, tokens: &mut Vec<(usize, Token)>) {
        let mut open = 0_usize;
        while let Some(next) = self.next() {
            let line = self.line;
            let token = match next {
                '{' => {
                    open += 1;
                    Token::Mark(next)
                }
                '}' if open == 0 && end.is_some() => return,
                '}' => {
                    open = open.saturating_sub(1);
                    Token::Mark(next)
                }
                '\'' | '"' => Token::Text(self.quoted(next)),
                '`' => {
                    self.template(tokens);
                    Token::Other
                }
                '/' => match self.rest.peek() {
                    Some('/') => {
                        while self.next_if(|one| !is_break(one)).is_some() {}
                        continue;
                    }
                    Some('*') => {
                        self.next();
                        self.comment();
                        continue;
                    }
                    _ => match slash(tokens) {
                        Slash::Pattern => {
                            self.pattern();
                            Token::Other
                        }
                        Slash::Either if self.is_quoting() => {
                            self.unclear(line, "a division that may be a pattern");
                            Token::Mark(next)
                        }
                        Slash::Either | Slash::Divides => Token::Mark(next),
                    },
                },
                _ if next.is_whitespace() => continue,
                _ if is_name(next) => {
                    let mut word = String::from(next);
                    while let Some(more) = self.next_if(is_name) {
                        word.push(more);
                    }
                    Token::Word(word)
                }
                _ => Token::Mark(next),
            };
            tokens.push((line, token));
        }
    }

    /// The next character, with its line counted.
    fn next(&mut self) -> Option<char> {
        let next = self.rest.next()?;
        // A `\r\n` is one break, counted at its end.
        if is_break(next) && !(next == '\r' && self.rest.peek() == Some(&'\n')) {
            self.line += 1;
        }
        Some(next)
    }

    /// The next character, when `is_wanted`.
    fn next_if(&mut self, is_wanted: impl FnOnce(char) -> bool) -> Option<char> {
        if self.rest.peek().copied().is_some_and(is_wanted) {
            self.next()
        } else {
            None
        }
    }

    /// The rest of a string that `quote` ends.
    fn quoted(&mut self, quote: char) -> String {
        let line = self.line;
        let mut text = String::new();
        while let Some(next) = self.next_if(|one| !matches!(one, '\n' | '\r')) {
            if next == quote {
                return text;
            }
            text.push(next);
            if next == '\\' {
                text.extend(self.next());
            }
        }
        self.unclear(line, ENDLESS);
        text
    }

    /// Passes over a template, and reads what stands in its `${}`.
    fn template(&mut self, tokens: &mut Vec<(usize, Token)>) {
        let line = self.line;
        while let Some(next) = self.next() {
            match next {
                '`' => return,
                '\\' => {
                    self.next();
                }
                '$' if self.next_if(|one| one == '{').is_some() => {
                    tokens.push((self.line, Token::Mark('(')));
                    self.until(Some('}'), tokens);
                    tokens.push((self.line, Token::Mark(')')));
                }
                _ => {}
            }
        }
        self.unclear(line, ENDLESS);
    }

    /// Passes over a comment that `*/` ends.
    fn comment(&mut self) {
        let line = self.line;
        while let Some(next) = self.next() {
            if next == '*' && self.next_if(|one| one == '/').is_some() {
                return;
            }
        }
        self.unclear(line, ENDLESS);
    }

    /// Passes over a regular expression.
    fn pattern(&mut self) {
        let line = self.line;
        let mut is_class = false;
        while let Some(next) = self.next_if(|one| !is_break(one)) {
            match next {
                '\\' => {
                    self.next();
                }
                '[' => is_class = true,
                ']' => is_class = false,
                '/' if !is_class => return,
                _ => {}
            }
        }
        self.unclear(line, ENDLESS);
    }
}

/// What a `/` is after `tokens`.
fn slash(tokens: &[(usize, Token)]) -> Slash {
    let mut before = tokens.iter().rev().map(|(_, token)| token);
    match (before.next(), before.next()) {
        // `if (a) /b/` and `(a) / b`; `a++ / b` and `a + +/b/`.
        (Some(Token::Mark(')' | '}')), _)
        | (Some(Token::Mark('+')), Some(Token::Mark('+')))
        | (Some(Token::Mark('-')), Some(Token::Mark('-'))) => Slash::Either,
        (Some(Token::Mark(']') | Token::Text(_) | Token::Other), _) => Slash::Divides,
        (Some(Token::Word(word)), _) if !BEFORE_VALUE.contains(&word.as_str()) => Slash::Divides,
        _ => Slash::Pattern,
    }
}

/// Whether `one` ends a line, as the language has it.
fn is_break(one: char) -> bool {
    matches!(one, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Whether `one` may stand in a name.
fn is_name(one: char) -> bool {
    one.is_alphanumeric() || one == '_' || one == '$'
}
