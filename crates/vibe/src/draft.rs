//! A draft as the rules read it: what the parser found, owned and without
//! the parser's types.

use std::collections::BTreeSet;

/// A whole draft.
#[derive(Debug)]
pub(crate) struct Draft {
    /// Its imports, in order.
    pub(crate) imports: Vec<Import>,
    /// What it declares beside the page, in order.
    pub(crate) stated: Vec<Stated>,
    /// The constants at the head of the page's function, as written.
    pub(crate) locals: Vec<String>,
    /// The names the page's own code uses, its constants' included.
    pub(crate) uses: BTreeSet<String>,
    /// What the page returns.
    pub(crate) root: Element,
}

/// One import.
#[derive(Debug)]
pub(crate) struct Import {
    /// The line it is on.
    pub(crate) line: usize,
    /// The module.
    pub(crate) module: String,
    /// The import as written.
    pub(crate) text: String,
    /// The names it gives the draft.
    pub(crate) names: Vec<String>,
    /// Whether each name is the module's own for it: no default, no
    /// namespace and no `as`.
    pub(crate) plain: bool,
}

/// One declaration of the draft's: a constant, a type, a function or a
/// component.
#[derive(Debug)]
pub(crate) struct Stated {
    /// The line it starts on.
    pub(crate) line: usize,
    /// Its name.
    pub(crate) name: String,
    /// The comment above it, as written.
    pub(crate) comment: Option<String>,
    /// The declaration as written.
    pub(crate) text: String,
    /// The names it uses.
    pub(crate) uses: BTreeSet<String>,
    /// The elements it holds, each with its line; none for what is no
    /// component.
    pub(crate) elements: Vec<(usize, String)>,
}

impl Stated {
    /// What the comment above it says, on one line.
    pub(crate) fn about(&self) -> Option<String> {
        let comment = self.comment.as_deref()?;
        let words: Vec<&str> = comment
            .lines()
            .flat_map(|line| {
                line.trim()
                    .trim_start_matches(['/', '*'])
                    .split_whitespace()
            })
            .filter(|word| *word != "*/")
            .collect();
        let about = words.join(" ");
        (!about.is_empty()).then_some(about)
    }

    /// Whether it is a component.
    pub(crate) const fn is_component(&self) -> bool {
        !self.elements.is_empty()
    }
}

/// One element.
#[derive(Clone, Debug)]
pub(crate) struct Element {
    /// The line it starts on.
    pub(crate) line: usize,
    /// Its tag; empty for a fragment.
    pub(crate) tag: String,
    /// Its attributes.
    pub(crate) attributes: Vec<Attribute>,
    /// What it holds. Text of white space alone is not among it.
    pub(crate) children: Vec<Child>,
}

/// One attribute.
#[derive(Clone, Debug)]
pub(crate) struct Attribute {
    /// Its name.
    pub(crate) name: String,
    /// Its value.
    pub(crate) value: Value,
}

/// An attribute's value.
#[derive(Clone, Debug)]
pub(crate) enum Value {
    /// None: the attribute alone.
    Set,
    /// Text, as written between its quotes.
    Text(String),
    /// Code, as written between its braces.
    Code(String),
}

/// What an element holds.
#[derive(Clone, Debug)]
pub(crate) enum Child {
    /// Text, as React joins its lines.
    Text(String),
    /// Code.
    Code(Vec<Piece>),
    /// An element.
    Element(Element),
}

/// A part of a child's code.
#[derive(Clone, Debug)]
pub(crate) enum Piece {
    /// Code, as written.
    Text(String),
    /// An element the code holds.
    Element(Element),
}

impl Element {
    /// The value of the attribute `name`.
    pub(crate) fn value(&self, name: &str) -> Option<&Value> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name == name)
            .map(|attribute| &attribute.value)
    }

    /// The text of the attribute `name`, when it is text.
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        match self.value(name)? {
            Value::Text(text) => Some(text),
            Value::Set | Value::Code(_) => None,
        }
    }

    /// The elements it holds itself, when it holds nothing else.
    pub(crate) fn elements(&self) -> Option<Vec<&Self>> {
        self.children
            .iter()
            .map(|child| match child {
                Child::Element(element) => Some(element),
                Child::Text(_) | Child::Code(_) => None,
            })
            .collect()
    }

    /// What it says, when that is text alone.
    pub(crate) fn says(&self) -> Option<&str> {
        match self.children.as_slice() {
            [Child::Text(text)] => Some(text.trim()),
            _ => None,
        }
    }
}
