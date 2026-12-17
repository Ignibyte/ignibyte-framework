//! A draft as the rules read it: its elements, as the reader found them.

use std::ops::Range;

use crate::fault::Fault;

/// A whole draft.
#[derive(Debug)]
pub(crate) struct Draft {
    /// Its `body`, or an element with no tag around all of it.
    pub(crate) root: Element,
    /// The places of what is never drawn.
    pub(crate) dropped: Vec<Range<usize>>,
    /// What of it cannot be read.
    pub(crate) faults: Vec<Fault>,
    /// What of it is read and not kept.
    pub(crate) lost: Vec<Fault>,
}

/// One element.
#[derive(Clone, Debug)]
pub(crate) struct Element {
    /// The line it starts on.
    pub(crate) line: usize,
    /// Its tag; empty for what stands around a draft with no `body`.
    pub(crate) tag: String,
    /// Its attributes.
    pub(crate) attributes: Vec<Attribute>,
    /// What it holds, the white space between its elements as one space.
    pub(crate) children: Vec<Child>,
    /// The comment right above it.
    pub(crate) comment: Option<String>,
    /// Where it is in the draft's text.
    pub(crate) place: Range<usize>,
    /// Where what it holds is.
    pub(crate) inner: Range<usize>,
}

/// One attribute.
#[derive(Clone, Debug)]
pub(crate) struct Attribute {
    /// Its name.
    pub(crate) name: String,
    /// Its value; empty when it has none.
    pub(crate) value: String,
    /// Where it is in the draft's text, with the white space before it.
    pub(crate) place: Range<usize>,
}

/// What an element holds.
#[derive(Clone, Debug)]
pub(crate) enum Child {
    /// Text.
    Text(String),
    /// An element.
    Element(Element),
}

impl Child {
    /// Whether it is white space alone.
    pub(crate) fn is_blank(&self) -> bool {
        matches!(self, Self::Text(text) if text.trim_ascii().is_empty())
    }
}

impl Element {
    /// The value of the attribute `name`.
    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name == name)
            .map(|attribute| attribute.value.as_str())
    }

    /// Its classes, as written.
    pub(crate) fn class(&self) -> &str {
        self.value("class").unwrap_or_default()
    }

    /// The elements it holds itself.
    pub(crate) fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(|child| match child {
            Child::Element(element) => Some(element),
            Child::Text(_) => None,
        })
    }

    /// The elements it holds itself, when it holds nothing else.
    pub(crate) fn only_elements(&self) -> Option<Vec<&Self>> {
        self.children
            .iter()
            .filter(|child| !child.is_blank())
            .map(|child| match child {
                Child::Element(element) => Some(element),
                Child::Text(_) => None,
            })
            .collect()
    }

    /// Whether it holds nothing but white space.
    pub(crate) fn is_empty(&self) -> bool {
        self.children.iter().all(Child::is_blank)
    }

    /// Everything it says, its elements' words too, trimmed.
    pub(crate) fn words(&self) -> String {
        fn gather(element: &Element, out: &mut String) {
            for child in &element.children {
                match child {
                    Child::Text(text) => out.push_str(text),
                    Child::Element(inner) => gather(inner, out),
                }
            }
        }
        let mut out = String::new();
        gather(self, &mut out);
        let words: Vec<&str> = out.split_ascii_whitespace().collect();
        words.join(" ")
    }

    /// It and every element in it, in the draft's order.
    pub(crate) fn all(&self) -> Vec<&Self> {
        let mut out = vec![self];
        for inner in self.elements() {
            out.extend(inner.all());
        }
        out
    }

    /// The icon it is, by its name at lucide.dev: as `data-lucide` says, or as
    /// the class of the package's own drawing does.
    pub(crate) fn icon(&self) -> Option<&str> {
        self.value("data-lucide").or_else(|| {
            let mut classes = self.class().split_ascii_whitespace();
            classes
                .find_map(|class| class.strip_prefix("lucide-"))
                .filter(|_| self.tag == "svg")
        })
    }
}
