//! Where in the HTML a template prints each value. The walk reads the text
//! between the statements as one run, so each arm of a condition is read after
//! the one before it.

use super::piece;
use super::piece::Shape;

/// What is around an attribute's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quote {
    /// Nothing.
    None,
    /// `'`.
    Single,
    /// `"`.
    Double,
}

/// Where a value is printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Among the words of an element.
    Words,
    /// In a script's or a stylesheet's text.
    Code,
    /// In a tag, where an attribute's name or the element's is.
    Tag,
    /// In the value of an attribute.
    Value {
        /// The attribute's name, in lower case.
        name: String,
        /// What is around the value.
        quote: Quote,
        /// Whether the value is this print and nothing else.
        is_whole: bool,
    },
}

/// A value a template prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Print {
    /// The expression.
    pub code: String,
    /// Its line, from 1.
    pub line: usize,
    /// Where it stands.
    pub place: Place,
}

/// Where the walk is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum At {
    /// Among words.
    #[default]
    Words,
    /// In a comment of HTML's.
    Comment,
    /// In the text of the element named, which holds no tag: a script or a
    /// stylesheet.
    Code(String),
    /// In a tag, in its name.
    Element,
    /// In a tag, between attributes or in the name of one.
    Attributes,
    /// After an attribute's `=`.
    Equals,
    /// In a value with no quote around it.
    Bare,
    /// In a value that ends with the letter.
    Quoted(char),
}

/// The walk over a template's text.
#[derive(Debug, Default)]
struct Walk {
    at: At,
    /// The name of the tag the walk is in, in lower case.
    element: String,
    /// The name of the attribute the walk is in, in lower case.
    attribute: String,
    /// What was read of the words or of the value the walk is in.
    read: String,
}

/// Each value the template `source` prints, in order.
#[must_use]
pub fn prints(source: &str) -> Vec<Print> {
    let mut walk = Walk::default();
    let mut out = Vec::new();
    let pieces = piece::pieces(source);
    for (nth, piece) in pieces.iter().enumerate() {
        match piece.shape {
            Shape::Text => walk.text(&piece.text),
            Shape::Tag | Shape::Comment => {}
            Shape::Print => {
                let next = pieces
                    .get(nth + 1)
                    .filter(|next| next.shape == Shape::Text)
                    .map_or("", |next| &next.text);
                out.push(Print {
                    code: piece.text.trim_matches(['-', '+']).trim().to_owned(),
                    line: piece.line,
                    place: walk.place(next),
                });
                walk.printed();
            }
        }
    }
    out
}

impl Walk {
    /// Where a value printed now stands, when `next` is the text after it.
    fn place(&self, next: &str) -> Place {
        let value = |quote, is_whole| Place::Value {
            name: self.attribute.clone(),
            quote,
            is_whole,
        };
        match &self.at {
            At::Words if self.read.ends_with('<') => Place::Tag,
            At::Words | At::Comment => Place::Words,
            At::Code(_) => Place::Code,
            At::Element | At::Attributes => Place::Tag,
            At::Equals | At::Bare => value(Quote::None, false),
            At::Quoted(quote) => value(
                if *quote == '\'' {
                    Quote::Single
                } else {
                    Quote::Double
                },
                self.read.is_empty() && next.starts_with(*quote),
            ),
        }
    }

    /// Goes past a value that was printed.
    fn printed(&mut self) {
        if self.at == At::Equals {
            self.at = At::Bare;
        }
        self.read.push('\u{FFFC}');
    }

    /// Goes past `text`.
    fn text(&mut self, text: &str) {
        for letter in text.chars() {
            self.letter(letter);
        }
    }

    /// Goes past `letter`.
    fn letter(&mut self, letter: char) {
        match self.at.clone() {
            At::Words => self.words(letter),
            At::Comment => {
                self.read.push(letter);
                if self.read.ends_with("-->") {
                    self.go(At::Words);
                }
            }
            At::Code(element) => {
                self.read.push(letter.to_ascii_lowercase());
                if self.read.ends_with(&format!("</{element}")) {
                    self.element = format!("/{element}");
                    self.go(At::Attributes);
                }
            }
            At::Element => match letter {
                '>' => self.close(),
                _ if letter.is_whitespace() => self.go(At::Attributes),
                _ => self.element.push(letter.to_ascii_lowercase()),
            },
            At::Attributes => self.attributes(letter),
            At::Equals => match letter {
                '"' | '\'' => self.go(At::Quoted(letter)),
                '>' => self.close(),
                _ if letter.is_whitespace() => {}
                _ => self.go(At::Bare),
            },
            At::Bare => match letter {
                '>' => self.close(),
                _ if letter.is_whitespace() => self.next_attribute(),
                _ => {}
            },
            At::Quoted(quote) if letter == quote => self.next_attribute(),
            At::Quoted(_) => self.read.push(letter),
        }
    }

    /// Goes past `letter` among words: `<` and a letter or a `/` begin a tag, and
    /// `<!--` a comment.
    fn words(&mut self, letter: char) {
        self.read.push(letter);
        if self.read.ends_with("<!--") {
            self.go(At::Comment);
        } else if (letter.is_ascii_alphabetic() || letter == '/')
            && self
                .read
                .strip_suffix(letter)
                .is_some_and(|read| read.ends_with('<'))
        {
            self.element = letter.to_ascii_lowercase().to_string();
            self.go(At::Element);
        }
    }

    /// Goes past `letter` between attributes, or in the name of one.
    fn attributes(&mut self, letter: char) {
        match letter {
            '>' => self.close(),
            '=' => self.go(At::Equals),
            _ if letter.is_whitespace() => " ".clone_into(&mut self.read),
            _ => {
                // A space before a name ends the one before it, and none before
                // the `=` that follows one.
                if self.read == " " {
                    self.attribute.clear();
                    self.read.clear();
                }
                self.attribute.push(letter.to_ascii_lowercase());
            }
        }
    }

    /// Goes on to the next attribute.
    fn next_attribute(&mut self) {
        self.attribute.clear();
        self.go(At::Attributes);
    }

    /// Goes past the end of a tag: into the text of a script or a stylesheet, or
    /// to words.
    fn close(&mut self) {
        self.attribute.clear();
        let at = match self.element.as_str() {
            "script" | "style" => At::Code(self.element.clone()),
            _ => At::Words,
        };
        self.go(at);
    }

    /// Goes to `at`, with nothing read there.
    fn go(&mut self, at: At) {
        self.at = at;
        self.read.clear();
    }
}
