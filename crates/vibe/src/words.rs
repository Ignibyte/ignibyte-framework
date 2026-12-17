//! The rules for words: a paragraph, a part of a line, a badge, and a line with
//! a link or a heavier word in it.

use crate::classes::Classes;
use crate::draft::Child;
use crate::draft::Element;
use crate::placed::Given;
use crate::placed::Placed;
use crate::rules::OWN;
use crate::rules::Rules;
use crate::rules::Within;

/// The elements a line of words holds.
pub(crate) const INLINE: [&str; 13] = [
    "a", "abbr", "b", "cite", "code", "em", "i", "kbd", "small", "span", "strong", "time", "u",
];

/// The elements that are drawn in a way of their own, which the library has no
/// word for.
const DRAWN: [&str; 6] = ["cite", "code", "em", "i", "kbd", "u"];

/// A part of a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Part {
    /// What it says.
    text: String,
    /// Where it leads.
    href: Option<String>,
    /// Its color, when it is another than the line's.
    tone: Option<&'static str>,
    /// Whether it is heavier than the text around it.
    is_strong: bool,
    /// The badge it is.
    badge: Option<&'static str>,
}

impl Part {
    /// Whether it is words and nothing else.
    fn is_plain(&self) -> bool {
        self.href.is_none() && self.tone.is_none() && !self.is_strong && self.badge.is_none()
    }

    /// Whether it is drawn as `other` is, so that the two are one part.
    fn is_as(&self, other: &Self) -> bool {
        self.href == other.href
            && self.tone == other.tone
            && self.is_strong == other.is_strong
            && self.badge.is_none()
            && other.badge.is_none()
    }

    /// It as a prop has it: its words alone when it is plain.
    fn given(&self) -> Given {
        if self.is_plain() {
            return Given::Text(self.text.clone());
        }
        let word = |name: &str, value: &str| (name.to_owned(), Given::Text(value.to_owned()));
        let mut out = vec![word("text", &self.text)];
        out.extend(self.href.as_deref().map(|href| word("href", href)));
        out.extend(self.badge.map(|badge| word("badge", badge)));
        out.extend(self.tone.map(|tone| word("tone", tone)));
        if self.is_strong {
            out.push(("strong".to_owned(), Given::Flag(true)));
        }
        Given::Named(out)
    }
}

/// `parts` as one value: the part alone when there is one.
pub(crate) fn given(parts: &[Part]) -> Given {
    match parts {
        [] => Given::Text(String::new()),
        [one] => one.given(),
        all => Given::List(all.iter().map(Part::given).collect()),
    }
}

/// Whether `children` are one line: words, and the elements a line holds.
pub(crate) fn is_line<'draft>(children: impl IntoIterator<Item = &'draft Child>) -> bool {
    let mut says = false;
    for child in children {
        match child {
            Child::Text(_) => says |= !child.is_blank(),
            Child::Element(element) => {
                if !is_inline(element) {
                    return false;
                }
                says = true;
            }
        }
    }
    says
}

/// Whether `element` is a part of a line.
fn is_inline(element: &Element) -> bool {
    let classes = Classes::of(element.class());
    // A link that is drawn as a button is one.
    let is_button = element.tag == "a" && classes.is_button();
    INLINE.contains(&element.tag.as_str())
        && element.icon().is_none()
        && element.value(crate::own::NAME).is_none()
        && !is_button
        && (is_line(&element.children) || (element.tag == "a" && element.is_empty()))
}

/// The badge with `classes` that says `text`.
pub(crate) fn badge(classes: &Classes, text: &str) -> Placed {
    Placed::new("Badge").says(text).word(
        "variant",
        Some(classes.ground().badge()).filter(|one| *one != "default"),
    )
}

impl Rules<'_> {
    /// The words `children` as the `classes` of `element` draw them.
    pub(crate) fn line(
        &mut self,
        element: &Element,
        classes: &Classes,
        children: &[Child],
        within: Within,
    ) -> Vec<Placed> {
        let whole = Part {
            is_strong: classes.is_strong() || ["b", "strong"].contains(&element.tag.as_str()),
            ..Part::default()
        };
        self.marked(element);
        let parts = self.parts(children, &whole);
        let is_inline = within == Within::Row || INLINE.contains(&element.tag.as_str());
        let drawn = |placed: Placed| {
            placed
                .word("size", classes.size())
                .word("tone", classes.tone())
                .word("align", classes.side().filter(|_| !is_inline))
                .flag("inline", is_inline)
        };
        match parts.as_slice() {
            [] => self.refuse(element, format!("it is drawn by its classes alone; {OWN}")),
            [one] if one.badge.is_some() => {
                vec![
                    Placed::new("Badge")
                        .says(&one.text)
                        .word("variant", one.badge.filter(|badge| *badge != "default")),
                ]
            }
            [one] if one.href.is_none() && one.tone.is_none() => {
                vec![drawn(Placed::new("Text").says(&one.text)).flag("strong", one.is_strong)]
            }
            all => {
                let held = all.iter().map(Part::given).collect();
                vec![drawn(
                    Placed::new("Words").set("parts", Some(Given::List(held))),
                )]
            }
        }
    }

    /// The parts of the line `children` are, each drawn as `around` is but for
    /// what its own element says, with no white space at either end.
    pub(crate) fn parts(&mut self, children: &[Child], around: &Part) -> Vec<Part> {
        let mut out: Vec<Part> = Vec::new();
        self.gather(children, around, &mut out);
        if let Some(first) = out.first_mut() {
            first.text = first.text.trim_ascii_start().to_owned();
        }
        if let Some(last) = out.last_mut() {
            last.text = last.text.trim_ascii_end().to_owned();
        }
        out.retain(|part| !part.text.is_empty());
        out
    }

    /// Adds the parts of `children` to `out`.
    fn gather(&mut self, children: &[Child], around: &Part, out: &mut Vec<Part>) {
        for child in children {
            match child {
                Child::Text(text) => {
                    let is_spaced = out.last().is_none_or(|last| last.text.ends_with(' '));
                    let text = if is_spaced {
                        text.trim_ascii_start()
                    } else {
                        text
                    };
                    if text.is_empty() {
                        continue;
                    }
                    let part = Part {
                        text: text.to_owned(),
                        ..around.clone()
                    };
                    match out.last_mut() {
                        Some(last) if last.is_as(&part) => last.text.push_str(&part.text),
                        _ => out.push(part),
                    }
                }
                Child::Element(element) => {
                    let classes = self.taken(element, &[]);
                    if classes.is_box() && element.tag != "a" {
                        out.push(Part {
                            text: element.words(),
                            badge: Some(classes.ground().badge()),
                            ..Part::default()
                        });
                        self.unmarked(element);
                        continue;
                    }
                    self.marked(element);
                    let is_strong = around.is_strong
                        || classes.is_strong()
                        || ["b", "strong"].contains(&element.tag.as_str());
                    let href = if element.tag == "a" {
                        self.href(element)
                    } else {
                        None
                    };
                    let inner = Part {
                        // The library draws a link its own way.
                        tone: classes
                            .tone()
                            .or(around.tone)
                            .filter(|_| element.tag != "a"),
                        href: href.or_else(|| around.href.clone()),
                        is_strong,
                        ..Part::default()
                    };
                    self.gather(&element.children, &inner, out);
                }
            }
        }
    }

    /// Says that `element` is not drawn its own way, when it has one.
    fn marked(&mut self, element: &Element) {
        if DRAWN.contains(&element.tag.as_str()) {
            let says = format!("`{}` is drawn as the words around it are", element.tag);
            self.lose(element, says);
        }
    }

    /// Where the link `element` leads; none, with the reason told, when a page
    /// cannot have it.
    pub(crate) fn href(&mut self, element: &Element) -> Option<String> {
        let href = element.value("href").unwrap_or_default();
        let says = if href.is_empty() {
            "a link says where it goes: `href`".to_owned()
        } else if href.starts_with('#') {
            self.lose(
                element,
                format!("`{href}` is no page of the app's; give the link one"),
            );
            return Some(href.to_owned());
        } else if !href.starts_with('/') || href.starts_with("//") {
            format!(
                "`{href}` is no address in the app, which begins with `/`; for a link out of it, {OWN}"
            )
        } else {
            return Some(href.to_owned());
        };
        self.refuse(element, says);
        None
    }
}
