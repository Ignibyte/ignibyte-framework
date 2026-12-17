//! The reader of a draft: HTML in, its elements out, each with its line and
//! its place in the text.
//!
//! It is stricter than a browser. An element that is not closed, a value with
//! no quotes around it and a name of a character it does not know are
//! [`Fault`]s: what is guessed at here would be another page than the one who
//! drew it saw.

use std::mem;
use std::ops::Range;

use crate::draft::Attribute;
use crate::draft::Child;
use crate::draft::Draft;
use crate::draft::Element;
use crate::fault::Fault;

/// The elements that hold nothing and are never closed.
const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// The elements whose text is no HTML.
const RAW: [&str; 2] = ["script", "style"];

/// The characters a draft may name, each by the name between `&` and `;`.
const NAMED: [(&str, char); 40] = [
    ("amp", '&'),
    ("apos", '\''),
    ("bull", '•'),
    ("cent", '¢'),
    ("check", '✓'),
    ("copy", '©'),
    ("darr", '↓'),
    ("deg", '°'),
    ("divide", '÷'),
    ("eacute", 'é'),
    ("emsp", '\u{2003}'),
    ("ensp", '\u{2002}'),
    ("euro", '€'),
    ("frac12", '½'),
    ("ge", '≥'),
    ("gt", '>'),
    ("hellip", '…'),
    ("infin", '∞'),
    ("laquo", '«'),
    ("larr", '←'),
    ("ldquo", '“'),
    ("le", '≤'),
    ("lsaquo", '‹'),
    ("lsquo", '‘'),
    ("lt", '<'),
    ("mdash", '—'),
    ("middot", '·'),
    ("minus", '−'),
    ("nbsp", '\u{a0}'),
    ("ndash", '–'),
    ("pound", '£'),
    ("quot", '"'),
    ("raquo", '»'),
    ("rarr", '→'),
    ("rdquo", '”'),
    ("reg", '®'),
    ("rsaquo", '›'),
    ("rsquo", '’'),
    ("times", '×'),
    ("trade", '™'),
];

/// The longest name of a character there is.
const LONGEST: usize = 32;

/// Reads the draft `text`.
pub(crate) fn read(text: &str) -> Draft {
    let mut reader = Reader {
        text,
        at: 0,
        open: vec![bare(0, text.len())],
        comment: None,
        dropped: Vec::new(),
        faults: Vec::new(),
        lost: Vec::new(),
    };
    while reader.at < text.len() {
        reader.step();
    }
    while reader.open.len() > 1 {
        reader.unclosed();
        reader.close(text.len(), text.len());
    }
    let root = reader.open.pop().unwrap_or_else(|| bare(0, text.len()));
    Draft {
        root: body(&root).cloned().unwrap_or(root),
        dropped: reader.dropped,
        faults: reader.faults,
        lost: reader.lost,
    }
}

/// An element with no tag, of the text from `start` to `end`.
fn bare(start: usize, end: usize) -> Element {
    Element {
        line: 1,
        tag: String::new(),
        attributes: Vec::new(),
        children: Vec::new(),
        comment: None,
        place: start..end,
        inner: start..end,
    }
}

/// The `body` in `root`, when the draft is a whole document.
fn body(root: &Element) -> Option<&Element> {
    root.elements().find_map(|one| match one.tag.as_str() {
        "body" => Some(one),
        "html" => body(one),
        _ => None,
    })
}

/// A draft being read.
struct Reader<'text> {
    /// The draft.
    text: &'text str,
    /// How far it is read.
    at: usize,
    /// The elements that are open, the outermost first.
    open: Vec<Element>,
    /// The comment just read, until something but white space follows it.
    comment: Option<String>,
    /// What the draft has that is never drawn: its scripts and its styles.
    dropped: Vec<Range<usize>>,
    /// What is not HTML as a draft has it.
    faults: Vec<Fault>,
    /// What is read and not kept.
    lost: Vec<Fault>,
}

impl Reader<'_> {
    /// What is not read yet.
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// The line of the place `at`.
    fn line(&self, at: usize) -> usize {
        let before = self.text.get(..at).unwrap_or_default();
        before.matches('\n').count() + 1
    }

    /// Says `says` of what is at `at`.
    fn fault(&mut self, at: usize, says: String) {
        self.faults.push(Fault::new(self.line(at), says));
    }

    /// Reads up to and past `end`, and gives what is before it: the rest of
    /// the draft when it has none.
    fn until(&mut self, end: &str) -> String {
        let rest = self.rest();
        let length = rest.find(end);
        let held = rest.get(..length.unwrap_or(rest.len())).unwrap_or_default();
        let held = held.to_owned();
        self.at += held.len() + length.map_or(0, |_| end.len());
        held
    }

    /// Reads one thing: a comment, a tag, or the text before the next.
    fn step(&mut self) {
        let rest = self.rest();
        let second = rest.chars().nth(1).unwrap_or(' ');
        if rest.starts_with("<!--") {
            let held = self.until("-->");
            let held: Vec<&str> = held
                .trim_start_matches("<!--")
                .split_ascii_whitespace()
                .collect();
            self.comment = Some(held.join(" "));
        } else if rest.starts_with("<!") {
            self.until(">");
        } else if rest.starts_with("</") {
            self.end();
        } else if rest.starts_with('<') && second.is_ascii_alphabetic() {
            self.start();
        } else {
            self.words();
        }
    }

    /// Reads the text before the next tag.
    fn words(&mut self) {
        let start = self.at;
        let rest = self.rest();
        // A `<` that begins no tag is text.
        let next = rest
            .match_indices('<')
            .map(|(at, _)| at)
            .find(|at| {
                let after = rest.get(at + 1..).and_then(|after| after.chars().next());
                after.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!'))
            })
            .unwrap_or(rest.len());
        let raw = rest.get(..next).unwrap_or_default().to_owned();
        self.at += raw.len();
        let text = collapsed(&self.decoded(&raw, start));
        if !text.trim_ascii().is_empty() {
            self.comment = None;
        }
        if let Some(open) = self.open.last_mut() {
            open.children.push(Child::Text(text));
        }
    }

    /// `raw`, which is at `start`, with each character it names.
    fn decoded(&mut self, raw: &str, start: usize) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some((before, after)) = rest.split_once('&') {
            out.push_str(before);
            let at = start + raw.len() - after.len();
            let name = after.split_once(';').map(|(name, _)| name).filter(|name| {
                !name.is_empty()
                    && name.len() <= LONGEST
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#')
            });
            let Some(name) = name else {
                out.push('&');
                rest = after;
                continue;
            };
            match character(name) {
                Some(letter) => out.push(letter),
                None => self.fault(
                    at,
                    format!("`&{name};` is not known here; write the character itself"),
                ),
            }
            rest = after.get(name.len() + 1..).unwrap_or_default();
        }
        out.push_str(rest);
        out
    }

    /// Reads a tag that opens an element.
    fn start(&mut self) {
        let start = self.at;
        self.at += 1;
        let tag = self.name();
        let is_drawing = tag == "svg" || self.open.iter().any(|one| one.tag == "svg");
        let tag = if is_drawing {
            tag
        } else {
            tag.to_ascii_lowercase()
        };
        let (attributes, is_closed) = self.attributes(&tag);
        let element = Element {
            line: self.line(start),
            attributes,
            children: Vec::new(),
            comment: mem::take(&mut self.comment),
            place: start..self.at,
            inner: self.at..self.at,
            tag,
        };
        let tag = element.tag.clone();
        if RAW.contains(&tag.as_str()) {
            self.raw(&element);
            return;
        }
        let is_void = VOID.contains(&tag.as_str());
        self.open.push(element);
        if is_void || (is_closed && is_drawing) {
            self.close(self.at, self.at);
        } else if is_closed {
            self.fault(
                start,
                format!("`<{tag} />` is not closed by its `/`; write `<{tag}></{tag}>`"),
            );
            self.close(self.at, self.at);
        }
    }

    /// Reads a name, of a tag or an attribute.
    fn name(&mut self) -> String {
        let rest = self.rest();
        let length = rest
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '>' | '/' | '=' | '"' | '<'))
            .unwrap_or(rest.len());
        let name = rest.get(..length).unwrap_or_default().to_owned();
        self.at += length;
        name
    }

    /// Reads the attributes of a `tag` and its end, and whether it closes
    /// itself.
    fn attributes(&mut self, tag: &str) -> (Vec<Attribute>, bool) {
        let mut out = Vec::new();
        loop {
            let before = self.at;
            let rest = self.rest();
            self.at += rest.len() - rest.trim_ascii_start().len();
            let rest = self.rest();
            if rest.is_empty() {
                self.fault(before, format!("the tag `<{tag}` has no end"));
                return (out, false);
            }
            if rest.starts_with("/>") {
                self.at += 2;
                return (out, true);
            }
            if rest.starts_with('>') {
                self.at += 1;
                return (out, false);
            }
            let start = self.at;
            let name = self.name();
            if name.is_empty() {
                // What begins no name is passed over, once it is told.
                let odd = self.rest().chars().next().unwrap_or_default();
                self.at += odd.len_utf8();
                self.fault(start, format!("`<{tag}` has a `{odd}` where a name is"));
                continue;
            }
            let value = self.value(&name);
            out.push(Attribute {
                name,
                value,
                place: before..self.at,
            });
        }
    }

    /// Reads the value of the attribute `name`: empty when it has none.
    fn value(&mut self, name: &str) -> String {
        let start = self.at;
        let Some(after) = self.rest().strip_prefix('=') else {
            return String::new();
        };
        let Some(quote) = after.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            self.at += 1;
            let value = self.name();
            self.fault(
                start,
                format!(
                    "the value of `{name}` has no quotes around it; write `{name}=\"{value}\"`"
                ),
            );
            return value;
        };
        self.at += 2;
        let raw = self.until(&quote.to_string());
        self.decoded(&raw, start + 2)
    }

    /// Reads past the text of `element`, which is no HTML, and says what is
    /// lost with it.
    fn raw(&mut self, element: &Element) {
        let tag = &element.tag;
        let held = self.until(&format!("</{tag}"));
        self.until(">");
        self.dropped.push(element.place.start..self.at);
        let says = if tag == "style" {
            "its `style` is not kept: a draft is drawn by its classes"
        } else if element
            .value("src")
            .is_some_and(|source| source.contains("tailwindcss") || source.contains("lucide"))
            || held.contains("lucide.createIcons")
        {
            // What draws a draft's classes and its icons in a browser.
            return;
        } else {
            "its `script` is not kept: a page runs none of its own"
        };
        self.lost.push(Fault::new(element.line, says));
    }

    /// Reads a tag that closes an element.
    fn end(&mut self) {
        let start = self.at;
        self.at += 2;
        let written = self.name();
        self.until(">");
        let is = |one: &Element| one.tag.eq_ignore_ascii_case(&written);
        self.comment = None;
        if !self.open.iter().skip(1).any(is) {
            self.fault(start, format!("`</{written}>` closes nothing"));
            return;
        }
        while self.open.last().is_some_and(|last| !is(last)) {
            self.unclosed();
            self.close(start, start);
        }
        self.close(start, self.at);
    }

    /// Says that the innermost open element is not closed.
    fn unclosed(&mut self) {
        if let Some(last) = self.open.last() {
            let says = format!("`<{}>` is not closed", last.tag);
            self.faults.push(Fault::new(last.line, says));
        }
    }

    /// Closes the innermost open element, whose text ends at `inner` and whose
    /// tag ends at `end`.
    fn close(&mut self, inner: usize, end: usize) {
        let Some(mut element) = self.open.pop() else {
            return;
        };
        element.inner.end = inner.max(element.inner.start);
        element.place.end = end.max(element.place.end);
        if let Some(holder) = self.open.last_mut() {
            holder.children.push(Child::Element(element));
        }
    }
}

/// The character `name` stands for, between `&` and `;`.
fn character(name: &str) -> Option<char> {
    let Some(number) = name.strip_prefix('#') else {
        return NAMED
            .iter()
            .find_map(|(known, letter)| (*known == name).then_some(*letter));
    };
    let number = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => number.parse().ok()?,
    };
    char::from_u32(number)
}

/// `text` as a browser draws it: each run of white space as one space.
fn collapsed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if !letter.is_ascii_whitespace() {
            out.push(letter);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}
