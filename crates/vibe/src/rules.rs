//! The rules: what each element of a draft becomes.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::classes::Classes;
use crate::classes::gap;
use crate::draft::Child;
use crate::draft::Element;
use crate::fault::Fault;
use crate::own;
use crate::own::Own;
use crate::placed::Given;
use crate::placed::Placed;
use crate::words;
use crate::words::INLINE;

/// Where an element stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Within {
    /// Among blocks, one under the other.
    Flow,
    /// Beside others, on a line.
    Row,
}

/// The elements that only hold others.
const HOLDERS: [&str; 15] = [
    "",
    "article",
    "aside",
    "body",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "header",
    "main",
    "p",
    "section",
];

/// The headings under a page's own.
pub(crate) const HEADINGS: [&str; 5] = ["h2", "h3", "h4", "h5", "h6"];

/// The attributes that say nothing a page keeps, or that a rule reads.
const READ: [&str; 18] = [
    "aria-hidden",
    "aria-label",
    "class",
    "colspan",
    "data-lucide",
    "for",
    "href",
    "id",
    "name",
    "rel",
    "role",
    "rowspan",
    "scope",
    "target",
    "title",
    "type",
    "value",
    "datetime",
];

/// What is said of what no component of the library draws.
pub(crate) const OWN: &str =
    "make it a component of the app's own: give it `data-component=\"<Name>\"`";

/// The rebuild of one draft's elements.
#[derive(Debug, Default)]
pub(crate) struct Rules<'draft> {
    /// The draft's text.
    pub(crate) text: &'draft str,
    /// The places of what of it is never drawn.
    pub(crate) dropped: Vec<Range<usize>>,
    /// What each label says, by the id of the control it is for.
    pub(crate) labels: BTreeMap<String, String>,
    /// What a button of the draft opens, by its id.
    pub(crate) opened: BTreeMap<String, Element>,
    /// The components of the app's own, in the draft's order.
    pub(crate) own: Vec<Own>,
    /// What cannot be rebuilt.
    pub(crate) faults: Vec<Fault>,
    /// What the page does not keep.
    pub(crate) lost: Vec<Fault>,
}

impl Rules<'_> {
    /// Says that `element` cannot be rebuilt, and gives nothing for it.
    pub(crate) fn refuse(&mut self, element: &Element, says: impl Into<String>) -> Vec<Placed> {
        self.faults.push(Fault::new(element.line, says));
        Vec::new()
    }

    /// Says what of `element` the page does not keep.
    pub(crate) fn lose(&mut self, element: &Element, says: impl Into<String>) {
        self.lost.push(Fault::new(element.line, says));
    }

    /// The classes of `element`, with what of them is lost said, and each of
    /// its attributes that a page cannot have refused.
    pub(crate) fn classes(&mut self, element: &Element) -> Classes {
        for attribute in &element.attributes {
            let name = attribute.name.as_str();
            let says = match name {
                "style" => "`style`: the app's policy lets no element have one; say it in classes"
                    .to_owned(),
                _ if name.starts_with("on") => {
                    format!("`{name}`: a page runs no script; take it out")
                }
                _ => continue,
            };
            self.faults.push(Fault::new(element.line, says));
        }
        let classes = Classes::of(element.class());
        for class in classes.lost() {
            self.lose(element, format!("`{class}` is not kept"));
        }
        classes
    }

    /// [`Rules::classes`], and each attribute of `element` that neither a rule
    /// nor `read` reads, as lost.
    pub(crate) fn taken(&mut self, element: &Element, read: &[&str]) -> Classes {
        for attribute in &element.attributes {
            let name = attribute.name.as_str();
            let is_known = READ.contains(&name)
                || read.contains(&name)
                || name == "style"
                || name.starts_with("on");
            if !is_known {
                self.lose(element, format!("the attribute `{name}` is not kept"));
            }
        }
        self.classes(element)
    }

    /// `children`, each rebuilt.
    pub(crate) fn children(&mut self, children: &[Child], within: Within) -> Vec<Placed> {
        let mut out = Vec::new();
        for child in children {
            match child {
                Child::Text(_) if child.is_blank() => {}
                Child::Text(text) => {
                    let text = text.trim_ascii();
                    out.push(Placed::new("Text").says(text).flag("inline", true));
                }
                Child::Element(element) => out.extend(self.element(element, within)),
            }
        }
        out
    }

    /// What `element` becomes, where it stands.
    pub(crate) fn element(&mut self, element: &Element, within: Within) -> Vec<Placed> {
        if element.value(own::NAME).is_some() {
            return self.owned(element);
        }
        if let Some(name) = element.icon() {
            return self.icon(element, name);
        }
        if let Some(placed) = self.piece(element) {
            return placed;
        }
        let tag = element.tag.as_str();
        match tag {
            "h1" => self.refuse(
                element,
                "a page has one `h1`, its title, and it stands first",
            ),
            _ if HEADINGS.contains(&tag) => self.heading(element),
            "a" => self.link(element, within),
            "button" => self.button(element),
            "table" => self.table(element),
            "ul" | "ol" => self.list(element),
            "label" => self.label(element),
            "input" | "select" | "textarea" => {
                let field = self.control(element, None);
                // One as wide as its row takes the room the row has left.
                if within == Within::Row && Classes::of(element.class()).takes_room() {
                    return vec![Placed::new("Stack").flag("grow", true).holding(field)];
                }
                field
            }
            "progress" => self.progress(element),
            "br" => self.refuse(element, "`br`: write two paragraphs"),
            "hr" => {
                self.lose(
                    element,
                    "`hr` is not kept: the library parts things by their distance",
                );
                Vec::new()
            }
            "nav" => self.refuse(
                element,
                "`nav`: the layout has the nav; a page holds what stands under it",
            ),
            "form" => {
                let says = crate::controls::form(element);
                self.refuse(element, says)
            }
            "li" => self.refuse(element, "an `li` stands in a `ul` or an `ol`"),
            _ if INLINE.contains(&tag) || HOLDERS.contains(&tag) => self.holder(element, within),
            _ => self.refuse(
                element,
                format!("`{tag}`: the library has no component for it; {OWN}"),
            ),
        }
    }

    /// A component of the app's own, which keeps its markup as it is.
    fn owned(&mut self, element: &Element) -> Vec<Placed> {
        let (found, given) = match own::read(self.text, &self.dropped, element) {
            Ok(found) => found,
            Err(faults) => {
                self.faults.extend(faults);
                return Vec::new();
            }
        };
        let name = found.name.clone();
        match self.own.iter_mut().find(|one| one.name == name) {
            Some(one) if one.markup != found.markup => {
                let line = one.line;
                return self.refuse(
                    element,
                    format!(
                        "`{name}` is another thing here than on line {line}; what differs between \
                         the two is a prop: give the element that says it `data-prop=\"<name>\"`, \
                         in both"
                    ),
                );
            }
            Some(one) => {
                if one.about.is_none() {
                    one.about = found.about;
                }
            }
            None => self.own.push(found),
        }
        let mut placed = Placed::new(&name);
        for (prop, says) in given {
            placed = placed.set(&prop, Some(Given::Text(says)));
        }
        vec![placed]
    }

    /// The icon `name`, as the library draws it.
    fn icon(&mut self, element: &Element, name: &str) -> Vec<Placed> {
        if let Some(says) = ignibyte_views::icons::refused(name) {
            return self.refuse(element, says);
        }
        let classes = self.classes(element);
        let size = Some(classes.icon()).filter(|size| *size != "md");
        vec![
            Placed::new("Icon")
                .word("name", Some(name))
                .word("size", size)
                .word("label", element.value("aria-label")),
        ]
    }

    /// A heading under the page's own.
    fn heading(&mut self, element: &Element) -> Vec<Placed> {
        let classes = self.taken(element, &[]);
        let level = level(&element.tag);
        let size = classes.heading().filter(|size| *size != "md");
        let held: Vec<&Child> = element
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .collect();
        // An icon before what it says stands beside it.
        let icon = match held.first() {
            Some(Child::Element(first)) => first.icon().map(|name| (first, name.to_owned())),
            _ => None,
        };
        let says = element.words();
        if says.is_empty() {
            return self.refuse(element, "a heading says something");
        }
        if !words::is_line(
            held.get(usize::from(icon.is_some())..)
                .unwrap_or_default()
                .iter()
                .copied(),
        ) {
            return self.refuse(element, format!("a heading holds words alone; {OWN}"));
        }
        self.unmarked(element);
        let heading = Placed::new("Heading")
            .says(&says)
            .number("level", Some(level).filter(|level| *level != 2))
            .word("size", size);
        match icon {
            Some((first, name)) => {
                let mut held = self.icon(first, &name);
                held.push(heading);
                vec![Placed::new("Row").word("gap", Some("sm")).holding(held)]
            }
            None => vec![heading],
        }
    }

    /// An element that only holds others: a field, a card, a row, a grid, a
    /// column, a line of words, or nothing at all around the one it holds.
    fn holder(&mut self, element: &Element, within: Within) -> Vec<Placed> {
        if let Some(field) = self.field(element) {
            return field;
        }
        let classes = self.taken(element, &[]);
        if element.is_empty() {
            return self.refuse(element, format!("it is drawn by its classes alone; {OWN}"));
        }
        if element.value("role") == Some("alert")
            && let Some(alert) = self.alert(element, &classes)
        {
            return vec![alert];
        }
        let is_line = words::is_line(&element.children);
        if is_line && classes.is_box() && INLINE.contains(&element.tag.as_str()) {
            return vec![words::badge(&classes, &element.words())];
        }
        if classes.is_box() {
            return vec![self.boxed(element, &classes)];
        }
        let nodes = self.placed(element, &classes, &element.children, within);
        if within == Within::Flow || !classes.takes_room() {
            return nodes;
        }
        // It takes the room a row has left, so what follows stands at the end.
        match nodes.as_slice() {
            [one] if one.component == "Stack" => vec![one.clone().flag("grow", true)],
            _ => vec![Placed::new("Stack").flag("grow", true).holding(nodes)],
        }
    }

    /// What `children` become, laid out as the `classes` of `element` say.
    fn placed(
        &mut self,
        element: &Element,
        classes: &Classes,
        children: &[Child],
        within: Within,
    ) -> Vec<Placed> {
        let is_laid = classes.is_row() || classes.has("grid") || classes.has("flex");
        let held = children.iter().filter(|child| !child.is_blank()).count();
        if words::is_line(children) && !(is_laid && held > 1) {
            return self.line(element, classes, children, within);
        }
        let distance = classes.gap().or_else(|| margin(children));
        let spaced =
            |placed: Placed| placed.word("gap", Some(gap(distance)).filter(|gap| *gap != "md"));
        if let Some(columns) = classes.columns() {
            let nodes = self.children(children, Within::Flow);
            let grid = Placed::new("Grid").number("columns", Some(columns));
            return vec![spaced(grid).holding(nodes)];
        }
        // Words and icons mixed with no class to lay them out stand on a line,
        // unless a block among them parts them.
        let is_mixed = children
            .iter()
            .any(|child| matches!(child, Child::Text(_)) && !child.is_blank())
            && children
                .iter()
                .all(|child| !matches!(child, Child::Element(one) if is_block(&one.tag)));
        if classes.is_row() || is_mixed {
            let nodes = self.children(children, Within::Row);
            let has_field = nodes.iter().any(Placed::is_field);
            let align = if has_field {
                Some("end")
            } else {
                classes.align()
            };
            let row = if classes.is_row() {
                spaced(Placed::new("Row")).word("align", align)
            } else {
                Placed::new("Row").word("gap", Some("sm"))
            };
            return vec![row.word("justify", classes.justify()).holding(nodes)];
        }
        let nodes = self.children(children, Within::Flow);
        if nodes.len() < 2 {
            return nodes;
        }
        let stack = spaced(Placed::new("Stack")).flag("divided", classes.is_divided());
        vec![stack.holding(nodes)]
    }

    /// A box: the library's card, with a heading when it begins with one.
    fn boxed(&mut self, element: &Element, classes: &Classes) -> Placed {
        let held: Vec<Child> = element
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .cloned()
            .collect();
        let mut card = Placed::new("Card");
        let mut rest = held.as_slice();
        let mut children = Vec::new();
        if let Some((head, after)) = headed(&held) {
            rest = after;
            let Head {
                title,
                about,
                beside,
                is_after,
            } = head;
            for one in std::iter::once(title).chain(about) {
                self.classes(one);
                self.unmarked(one);
            }
            let says = about.map(Element::words);
            if beside.is_empty() {
                let level = Some(level(&title.tag)).filter(|level| *level != 2);
                card = card
                    .word("title", Some(title.words().as_str()))
                    .word("about", says.as_deref())
                    .number("level", level);
            } else {
                let heading = Placed::new("Heading")
                    .says(&title.words())
                    .number("level", Some(level(&title.tag)).filter(|level| *level != 2))
                    .word("size", classes.is_compact().then_some("sm"));
                let about =
                    says.map(|says| Placed::new("Text").says(&says).word("tone", Some("muted")));
                // As far apart as the card's own heading and its line, so that cards
                // side by side line up.
                let close = |held| Placed::new("Stack").word("gap", Some("xs")).holding(held);
                // The line under the heading stays on the side of what is
                // beside them that the draft has it on: the order is read.
                let (left, under) = match about {
                    Some(about) if is_after => (heading, Some(about)),
                    Some(about) => (close(vec![heading, about]), None),
                    None => (heading, None),
                };
                let is_tall = left.component == "Stack";
                let mut line = vec![left];
                line.extend(self.children(beside, Within::Row));
                let row = Placed::new("Row")
                    .word("align", is_tall.then_some("start"))
                    .word("justify", Some("between"))
                    .holding(line);
                children.push(match under {
                    Some(under) => close(vec![row, under]),
                    None => row,
                });
            }
        }
        if !rest.is_empty() {
            let inner = self.placed(element, classes, rest, Within::Flow);
            match inner.as_slice() {
                // A card spaces what it holds itself.
                [one] if one.component == "Stack" && one.props.is_empty() => {
                    children.extend(one.holds.iter().cloned());
                }
                _ => children.extend(inner),
            }
        }
        card.flag("compact", classes.is_compact()).holding(children)
    }

    /// The alert `element` is, when it holds a line or two of words.
    fn alert(&mut self, element: &Element, classes: &Classes) -> Option<Placed> {
        let held: Vec<&Child> = element
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .collect();
        let lines: Vec<String> = if words::is_line(&element.children) {
            vec![element.words()]
        } else {
            held.iter()
                .filter(|child| !matches!(child, Child::Element(one) if one.icon().is_some()))
                .map(|child| match child {
                    Child::Element(one) if words::is_line(&one.children) => Some(one.words()),
                    Child::Element(_) | Child::Text(_) => None,
                })
                .collect::<Option<_>>()?
        };
        let mut has_icon = false;
        for one in element.all().into_iter().skip(1) {
            has_icon |= one.icon().is_some();
            self.unmarked(one);
        }
        let (title, says) = match lines.split_first() {
            Some((title, rest)) if !rest.is_empty() => (Some(title.clone()), rest.join(" ")),
            _ => (None, lines.concat()),
        };
        Some(
            Placed::new("Alert")
                .says(&says)
                .word("title", title.as_deref())
                .word("variant", classes.ground().alert())
                .flag("bare", !has_icon),
        )
    }

    /// Says that a mark of the words in `element`, a link or a heavier part, is
    /// not kept, where the library takes plain words.
    pub(crate) fn unmarked(&mut self, element: &Element) {
        for one in element.elements() {
            if one.icon().is_some() {
                continue;
            }
            self.lose(
                one,
                format!("`{}` is drawn as the words around it are", one.tag),
            );
        }
    }
}

/// The level of the heading `tag`; the library has three under a page's own.
fn level(tag: &str) -> i64 {
    match tag {
        "h2" => 2,
        "h3" => 3,
        _ => 4,
    }
}

/// Whether an element `tag` stands on lines of its own.
fn is_block(tag: &str) -> bool {
    HEADINGS.contains(&tag) || (HOLDERS.contains(&tag) && !INLINE.contains(&tag))
}

/// The head of a box.
struct Head<'draft> {
    /// Its heading.
    title: &'draft Element,
    /// The line under the heading.
    about: Option<&'draft Element>,
    /// What stands beside the heading.
    beside: &'draft [Child],
    /// Whether that line comes after what stands beside the heading.
    is_after: bool,
}

/// The head of a box that holds `held`, with no white space among it, and what
/// comes after the head; none when it has none.
fn headed(held: &[Child]) -> Option<(Head<'_>, &[Child])> {
    let is_title = |tag: &str| HEADINGS.contains(&tag);
    let (Child::Element(first), rest) = held.split_first()? else {
        return None;
    };
    // A line under the heading that stands after its block.
    let next = match rest.first() {
        Some(Child::Element(next)) if is_quiet(next) => Some(next),
        _ => None,
    };
    let under = |about: Option<&'_ Element>| about.is_none() && next.is_some();
    let after = |taken: bool| rest.get(usize::from(taken)..).unwrap_or_default();
    if let Some((title, about)) = titled(first, is_title) {
        let takes = first.tag == title.tag && under(about);
        let found = Head {
            title,
            about: about.or(next.filter(|_| takes)),
            beside: &[],
            is_after: false,
        };
        return Some((found, after(takes)));
    }
    let classes = Classes::of(first.class());
    if !classes.is_row() || classes.is_box() {
        return None;
    }
    let at = first.children.iter().position(|child| !child.is_blank())?;
    let Some(Child::Element(left)) = first.children.get(at) else {
        return None;
    };
    let (title, about) = titled(left, is_title)?;
    let takes = under(about);
    let found = Head {
        title,
        about: about.or(next.filter(|_| takes)),
        beside: first.children.get(at + 1..).unwrap_or_default(),
        is_after: takes,
    };
    Some((found, after(takes)))
}

/// Whether `element` is a paragraph that may stand under a heading as what it
/// is about: words, in no larger type than the text around it, and not heavy.
fn is_quiet(element: &Element) -> bool {
    let classes = Classes::of(element.class());
    element.tag == "p"
        && words::is_line(&element.children)
        && matches!(classes.size(), None | Some("sm" | "md"))
        && !classes.is_strong()
}

/// The heading `element` is, or the one it holds with at most a paragraph of
/// plain words after it. `is_title` says which tags are one.
pub(crate) fn titled(
    element: &Element,
    is_title: impl Fn(&str) -> bool,
) -> Option<(&Element, Option<&Element>)> {
    let is_plain = |one: &Element| words::is_line(&one.children);
    if is_title(&element.tag) {
        return is_plain(element).then_some((element, None));
    }
    if !HOLDERS.contains(&element.tag.as_str()) || Classes::of(element.class()).is_box() {
        return None;
    }
    match element.only_elements()?.as_slice() {
        [title] if is_title(&title.tag) && is_plain(title) => Some((title, None)),
        [title, about] if is_title(&title.tag) && is_plain(title) && about.tag == "p" => {
            is_plain(about).then_some((title, Some(about)))
        }
        _ => None,
    }
}

/// The widest margin between `children`.
fn margin(children: &[Child]) -> Option<f64> {
    children
        .iter()
        .filter_map(|child| match child {
            Child::Element(element) => Classes::of(element.class()).margin(),
            Child::Text(_) => None,
        })
        .reduce(f64::max)
}
