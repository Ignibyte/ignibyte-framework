//! The rules: what each element of a draft becomes.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::slice;

use crate::classes::Classes;
use crate::classes::Ground;
use crate::classes::gap;
use crate::draft::Child;
use crate::draft::Element;
use crate::draft::Piece;
use crate::draft::Value;
use crate::fault::Fault;
use crate::node::Built;
use crate::node::Node;

/// Where an element stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Within {
    /// Among blocks, one after the other or side by side.
    Flow,
    /// In a line of text.
    Line,
}

/// The elements a line of text holds.
const INLINE: [&str; 12] = [
    "a", "abbr", "b", "cite", "code", "em", "i", "kbd", "small", "span", "strong", "time",
];

/// The elements that only hold others.
const HOLDERS: [&str; 13] = [
    "",
    "article",
    "aside",
    "dd",
    "div",
    "dl",
    "dt",
    "figure",
    "figcaption",
    "footer",
    "header",
    "main",
    "section",
];

/// The controls of a field.
const CONTROLS: [&str; 3] = ["input", "select", "textarea"];

/// The attributes a control keeps, each by its own name.
const KEPT: [&str; 13] = [
    "aria-label",
    "autoComplete",
    "defaultChecked",
    "defaultValue",
    "disabled",
    "id",
    "max",
    "maxLength",
    "min",
    "placeholder",
    "rows",
    "step",
    "type",
];

/// The attributes that say nothing a page keeps.
const SILENT: [&str; 6] = ["className", "id", "key", "role", "title", "htmlFor"];

/// The rebuild of one draft's elements.
#[derive(Debug, Default)]
pub(crate) struct Rules {
    /// The names the page imports, by module.
    pub(crate) imports: BTreeMap<String, BTreeSet<String>>,
    /// The module of each component the page may hold beside what the rules
    /// put there: those the draft declares, and those of the app's it imports.
    pub(crate) components: BTreeMap<String, String>,
    /// The icon each of the draft's names from `lucide-react` draws.
    pub(crate) icons: BTreeMap<String, &'static str>,
    /// What cannot be rebuilt.
    pub(crate) faults: Vec<Fault>,
    /// What the page does not keep.
    pub(crate) lost: Vec<Fault>,
}

impl Rules {
    /// The library's component `name` around `children`, imported from the
    /// file `file`.
    fn library(&mut self, file: &str, name: &str, children: Vec<Node>) -> Built {
        self.import(&format!("@/components/ui/{file}"), name);
        Built::new(name, children)
    }

    /// Has the page import `name` from `module`.
    pub(crate) fn import(&mut self, module: &str, name: &str) {
        self.imports
            .entry(module.to_owned())
            .or_default()
            .insert(name.to_owned());
    }

    /// Says that `element` cannot be rebuilt, and gives nothing for it.
    fn refuse(&mut self, element: &Element, says: impl Into<String>) -> Node {
        self.faults.push(Fault::new(element.line, says));
        Node::Several(Vec::new())
    }

    /// The classes of `element`, with what of them is lost said, and each of
    /// its attributes that a page cannot have refused.
    pub(crate) fn classes(&mut self, element: &Element) -> Classes {
        for attribute in &element.attributes {
            let name = attribute.name.as_str();
            let says = match name {
                "style" | "dangerouslySetInnerHTML" | "ref" => format!(
                    "`{name}`: a page has none; put this in a component of its own, declared in this file"
                ),
                "className" if matches!(attribute.value, Value::Code(_)) => {
                    "its classes depend on a value; put this in a component of its own, declared in this file".to_owned()
                }
                _ if name.starts_with("on") => format!(
                    "`{name}`: a page answers no event; put this in a component of its own, declared in this file"
                ),
                _ => continue,
            };
            self.faults.push(Fault::new(element.line, says));
        }
        let classes = Classes::of(element.text("className").unwrap_or_default());
        for class in classes.lost() {
            let says = format!("`{class}` is not kept");
            self.lost.push(Fault::new(element.line, says));
        }
        classes
    }

    /// What the attributes of `element` that nothing else reads say, as
    /// lost. `read` are the ones its rule takes.
    fn unread(&mut self, element: &Element, read: &[&str]) {
        for attribute in &element.attributes {
            let name = attribute.name.as_str();
            let known = SILENT.contains(&name)
                || read.contains(&name)
                || name.starts_with("on")
                || name == "style"
                || name == "ref";
            if !known {
                let says = format!("the attribute `{name}` is not kept");
                self.lost.push(Fault::new(element.line, says));
            }
        }
    }

    /// `children`, each rebuilt.
    pub(crate) fn children(&mut self, children: &[Child], within: Within) -> Vec<Node> {
        children
            .iter()
            .map(|child| match child {
                Child::Text(text) if within == Within::Line => Node::Text(text.clone()),
                Child::Text(text) => Node::Text(text.trim().to_owned()),
                Child::Code(pieces) => self.code(pieces, within),
                Child::Element(element) => self.element(element, within),
            })
            .filter(|node| !matches!(node, Node::Several(none) if none.is_empty()))
            .collect()
    }

    /// Code, with each element in it rebuilt.
    fn code(&mut self, pieces: &[Piece], within: Within) -> Node {
        Node::Code(
            pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Text(text) => text.clone(),
                    Piece::Element(element) => self.element(element, within).value(0),
                })
                .collect(),
        )
    }

    /// What `element` becomes, where it stands.
    pub(crate) fn element(&mut self, element: &Element, within: Within) -> Node {
        let node = self.ruled(element, within);
        let Some(key) = element.value("key") else {
            return node;
        };
        let key = match key {
            Value::Text(text) => format!("key=\"{text}\""),
            Value::Code(code) => format!("key={{{code}}}"),
            Value::Set => "key".to_owned(),
        };
        match node {
            Node::Element(mut built) => {
                built.props.insert(0, key);
                built.into()
            }
            // Only an element has a key.
            other => {
                let mut built = self.library("text", "Text", vec![other]).line();
                built.props.push(key);
                built.flag("inline", within == Within::Line).into()
            }
        }
    }

    /// [`Rules::element`], without the key.
    fn ruled(&mut self, element: &Element, within: Within) -> Node {
        let tag = element.tag.as_str();
        match tag {
            "h1" => self.refuse(element, "a page has one `h1`, its title, and it stands first"),
            "h2" | "h3" | "h4" | "h5" | "h6" => self.heading(element, None),
            "p" => self.text(element, Within::Flow),
            "a" | "Link" => self.link(element),
            "button" => self.button(element),
            "table" | "thead" | "tbody" | "tfoot" | "tr" | "th" | "td" | "caption" => {
                self.table(element)
            }
            "ul" | "ol" => self.list(element),
            "label" => self.label(element),
            "input" | "select" | "textarea" => self.control(element, None),
            "option" => self.option(element),
            "br" => self.refuse(element, "`br`: write two paragraphs"),
            "hr" => {
                let says = "`hr` is not kept: the library parts things by their distance";
                self.lost.push(Fault::new(element.line, says));
                Node::Several(Vec::new())
            }
            "nav" => self.refuse(
                element,
                "`nav`: the layout has the nav; a page holds what stands under it",
            ),
            "form" => {
                let says = form(element);
                self.refuse(element, says)
            }
            "li" => self.refuse(element, "an `li` stands in a `ul` or an `ol`"),
            "img" | "svg" | "picture" | "video" | "canvas" | "iframe" | "audio" => self.refuse(
                element,
                format!(
                    "`{tag}`: the library has none; put it in a component of its own, declared in this file"
                ),
            ),
            _ if INLINE.contains(&tag) => self.inline(element, within),
            _ if HOLDERS.contains(&tag) => self.holder(element, within),
            _ if tag.starts_with(|c: char| c.is_ascii_uppercase()) => self.component(element),
            _ => self.refuse(
                element,
                format!("`{tag}`: no rule rebuilds it; put it in a component of its own, declared in this file"),
            ),
        }
    }

    /// The icon `name` of `lucide-react`, as the library draws it.
    fn icon(&mut self, element: &Element, name: &str) -> Node {
        let classes = self.classes(element);
        let label = match element.value("aria-label") {
            Some(Value::Text(text)) => Some(format!("label=\"{text}\"")),
            Some(Value::Code(code)) => Some(format!("label={{{code}}}")),
            Some(Value::Set) | None => None,
        };
        let given = match element.value("size") {
            Some(Value::Code(pixels)) => pixels.parse::<f64>().ok().map(|pixels| pixels / 4.0),
            _ => None,
        };
        self.library("icon", "Icon", Vec::new())
            .set("name", Some(name))
            .set("size", classes.icon(given))
            .with(label)
            .into()
    }

    /// A component the draft has from its own file or the app's library.
    fn component(&mut self, element: &Element) -> Node {
        let tag = &element.tag;
        if let Some(name) = self.icons.get(tag).copied() {
            return self.icon(element, name);
        }
        let Some(module) = self.components.get(tag).cloned() else {
            return self.refuse(
                element,
                format!("`{tag}` is neither declared in this file nor one of the app's components"),
            );
        };
        self.import(&module, tag);
        let mut props = Vec::new();
        for attribute in &element.attributes {
            let name = attribute.name.as_str();
            match (&attribute.value, name) {
                (_, "key") => {}
                (_, "className" | "style") => {
                    let says = format!("`{name}` on `{tag}` is not kept: a component draws itself");
                    self.lost.push(Fault::new(element.line, says));
                }
                (Value::Set, _) => props.push(name.to_owned()),
                (Value::Text(text), _) => props.push(format!("{name}=\"{text}\"")),
                (Value::Code(code), _) => props.push(format!("{name}={{{code}}}")),
            }
        }
        let line = is_line(&element.children);
        let within = if line { Within::Line } else { Within::Flow };
        let mut built = Built::new(tag, self.children(&element.children, within));
        built.line = line;
        built.props = props;
        built.into()
    }

    /// A heading under the page's own, `size` when its place says how large.
    fn heading(&mut self, element: &Element, size: Option<&str>) -> Node {
        let classes = self.classes(element);
        self.unread(element, &[]);
        let level = match element.tag.as_str() {
            "h2" => "2",
            "h3" => "3",
            _ => "4",
        };
        let children = self.children(&element.children, Within::Line);
        let size = size.or(classes.heading()).filter(|size| *size != "md");
        self.library("heading", "Heading", children)
            .line()
            .with(Some(format!("level={{{level}}}")))
            .set("size", size)
            .into()
    }

    /// Words: a paragraph, or a part of one when they stand in a line.
    fn text(&mut self, element: &Element, within: Within) -> Node {
        let classes = self.classes(element);
        self.unread(element, &["dateTime"]);
        self.words(element, &classes, &element.children, within)
    }

    /// The words `children` as the `classes` of `element` draw them.
    fn words(
        &mut self,
        element: &Element,
        classes: &Classes,
        children: &[Child],
        within: Within,
    ) -> Node {
        let strong = classes.is_strong() || ["b", "strong"].contains(&element.tag.as_str());
        let children = self.children(children, Within::Line);
        let inline = within == Within::Line;
        if matches!(element.tag.as_str(), "em" | "i" | "code" | "kbd") {
            let says = format!("`{}` is drawn as the words around it are", element.tag);
            self.lost.push(Fault::new(element.line, says));
        }
        let said = classes.size().is_some() || classes.tone().is_some() || strong;
        if inline && !said {
            return Node::Several(children);
        }
        self.library("text", "Text", children)
            .line()
            .flag("inline", inline)
            .set("size", classes.size())
            .set("tone", classes.tone())
            .flag("strong", strong)
            .set("align", classes.side().filter(|_| !inline))
            .into()
    }

    /// A part of a line of text: a badge, or words.
    fn inline(&mut self, element: &Element, within: Within) -> Node {
        let classes = Classes::of(element.text("className").unwrap_or_default());
        if !is_line(&element.children) && !element.children.is_empty() {
            return self.holder(element, within);
        }
        if classes.is_box() && classes.is_padded() && !element.children.is_empty() {
            self.classes(element);
            self.unread(element, &[]);
            let children = self.children(&element.children, Within::Line);
            let variant = match classes.ground() {
                Ground::Plain => Some("outline"),
                Ground::Soft | Ground::Tinted => Some("secondary"),
                Ground::Red => Some("destructive"),
                Ground::Full => None,
            };
            return self
                .library("badge", "Badge", children)
                .line()
                .set("variant", variant)
                .into();
        }
        if element.children.is_empty() {
            return self.refuse(
                element,
                "it is drawn by its classes alone; put it in a component of its own, declared in this file",
            );
        }
        if classes.is_row() || within == Within::Line || element.tag != "span" {
            return self.text(element, Within::Line);
        }
        match self.text(element, Within::Line) {
            // Words among blocks need an element to stand in.
            Node::Several(children) => self
                .library("text", "Text", children)
                .line()
                .flag("inline", true)
                .into(),
            node => node,
        }
    }

    /// A link, drawn as a button when its classes do.
    fn link(&mut self, element: &Element) -> Node {
        let classes = self.classes(element);
        let drawn = classes.is_box() && (classes.is_padded() || classes.is_wide());
        if !drawn {
            self.unread(element, &["href", "target", "rel"]);
        }
        let href = match element.value("href") {
            Some(Value::Text(text)) if text.contains("://") || text.starts_with("mailto:") => {
                return self.refuse(
                    element,
                    "a link out of the app; put it in a component of its own, declared in this file",
                );
            }
            Some(Value::Text(text)) => format!("href=\"{text}\""),
            Some(Value::Code(code)) => format!("href={{{code}}}"),
            Some(Value::Set) | None => {
                return self.refuse(element, "a link says where it goes: `href`");
            }
        };
        self.import("@inertiajs/react", "Link");
        if drawn {
            let (icon, children) = match self.labeled(element) {
                Ok(labeled) => labeled,
                Err(refused) => return refused,
            };
            let alone = children.is_empty();
            let label = if alone { "aria-label" } else { "href" };
            self.unread(element, &["href", "target", "rel", label]);
            let link = Built::new("Link", children)
                .line()
                .with(Some(href))
                .with(prop(element, "aria-label").filter(|_| alone));
            let mut built = self.drawn_as_button(&classes, vec![link.into()], alone);
            built.props.insert(0, "asChild".to_owned());
            return built.set("icon", icon).into();
        }
        let worded = is_line(&element.children);
        let inner = if worded { Within::Line } else { Within::Flow };
        let mut link = Built::new("Link", self.children(&element.children, inner)).with(Some(href));
        link.line = worded;
        let (size, tone) = (classes.size(), classes.tone());
        let colored = !classes.lost().is_empty() && tone.is_none();
        let tone = if colored { Some("link") } else { tone };
        let strong = classes.is_strong();
        if !worded || (size.is_none() && tone.is_none() && !strong) {
            return link.into();
        }
        self.library("text", "Text", vec![link.into()])
            .line()
            .flag("inline", true)
            .set("size", size)
            .set("tone", tone)
            .flag("strong", strong)
            .into()
    }

    /// The icon a button opens with, and what it says after it; the refusal
    /// of one that holds more than words and icons, or that says nothing.
    fn labeled(&mut self, element: &Element) -> Result<(Option<&'static str>, Vec<Node>), Node> {
        let blank = |child: &&Child| matches!(child, Child::Text(text) if text.trim().is_empty());
        let before = element.children.iter().take_while(blank).count();
        let held = element.children.get(before..).unwrap_or_default();
        let icon = match held.first() {
            Some(Child::Element(first)) => self.icons.get(&first.tag).copied(),
            _ => None,
        };
        let said = held.get(usize::from(icon.is_some())..).unwrap_or_default();
        if said.iter().all(|child| blank(&child)) {
            return if icon.is_some() && element.value("aria-label").is_some() {
                Ok((icon, Vec::new()))
            } else {
                Err(self.refuse(
                    element,
                    "a button says what it does: in words, or as the `aria-label` of one with an icon alone",
                ))
            };
        }
        let fits = said.iter().all(|child| match child {
            Child::Element(part) if self.icons.contains_key(&part.tag) => true,
            child => is_line(slice::from_ref(child)),
        });
        if !fits {
            return Err(self.refuse(
                element,
                "a button holds words and icons; put this one in a component of its own, declared in this file",
            ));
        }
        let mut children = self.children(said, Within::Line);
        if let Some(Node::Text(text)) = children.first_mut().filter(|_| icon.is_some()) {
            *text = text.trim_start().to_owned();
        }
        Ok((icon, children))
    }

    /// The library's button around `children`, as `classes` draw one, or a
    /// square one when its icon stands `alone`.
    fn drawn_as_button(&mut self, classes: &Classes, children: Vec<Node>, alone: bool) -> Built {
        let variant = match classes.ground() {
            Ground::Full => None,
            Ground::Red => Some("destructive"),
            Ground::Soft | Ground::Tinted => Some("secondary"),
            Ground::Plain if classes.is_box() => Some("outline"),
            Ground::Plain => Some("ghost"),
        };
        self.library("button", "Button", children)
            .line()
            .set("variant", variant)
            .set(
                "size",
                match (alone, classes.is_small()) {
                    (true, true) => Some("icon-sm"),
                    (true, false) => Some("icon"),
                    (false, true) => Some("sm"),
                    (false, false) => None,
                },
            )
            .flag("wide", classes.is_wide())
    }

    /// A button.
    fn button(&mut self, element: &Element) -> Node {
        let classes = self.classes(element);
        let (icon, children) = match self.labeled(element) {
            Ok(labeled) => labeled,
            Err(refused) => return refused,
        };
        let alone = children.is_empty();
        let label = if alone { "aria-label" } else { "type" };
        self.unread(element, &["type", "disabled", label]);
        let mut built = self.drawn_as_button(&classes, children, alone);
        let kind = element.text("type").unwrap_or("button");
        built.props.insert(0, format!("type=\"{kind}\""));
        built
            .set("icon", icon)
            .with(prop(element, "aria-label").filter(|_| alone))
            .with(prop(element, "disabled"))
            .into()
    }

    /// A table, or a part of one.
    fn table(&mut self, element: &Element) -> Node {
        let classes = self.classes(element);
        self.unread(element, &["colSpan", "rowSpan", "scope"]);
        let (name, cell) = match element.tag.as_str() {
            "table" => ("Table", false),
            "thead" => ("TableHeader", false),
            "tbody" => ("TableBody", false),
            "tfoot" => ("TableFooter", false),
            "tr" => ("TableRow", false),
            "th" => ("TableHead", true),
            "td" => ("TableCell", true),
            _ => ("TableCaption", true),
        };
        if !cell {
            let children = self.children(&element.children, Within::Flow);
            return self.library("table", name, children).into();
        }
        let line = element.children.is_empty() || is_line(&element.children);
        let mut children = if line {
            self.children(&element.children, Within::Line)
        } else {
            self.children(&element.children, Within::Flow)
        };
        let (tone, strong) = (classes.tone(), classes.is_strong() && name == "TableCell");
        if line && !children.is_empty() && (tone.is_some() || strong) {
            children = vec![
                self.library("text", "Text", children)
                    .line()
                    .flag("inline", true)
                    .set("tone", tone)
                    .flag("strong", strong)
                    .into(),
            ];
        }
        let side = match classes.side() {
            Some("end") => Some("right"),
            side => side,
        };
        let mut built = self.library("table", name, children);
        built.line = line;
        let aligned = side.filter(|_| name != "TableCaption");
        built
            .set("align", aligned)
            .with(prop(element, "colSpan"))
            .with(prop(element, "rowSpan"))
            .into()
    }

    /// A list.
    fn list(&mut self, element: &Element) -> Node {
        let classes = self.classes(element);
        self.unread(element, &[]);
        let mut parted = classes.is_parted();
        let mut children = Vec::new();
        for child in &element.children {
            children.push(match child {
                Child::Element(item) if item.tag == "li" => {
                    parted |= Self::parts(item);
                    self.item(item)
                }
                Child::Code(pieces) => {
                    let mut code = String::new();
                    for piece in pieces {
                        match piece {
                            Piece::Text(text) => code.push_str(text),
                            Piece::Element(item) if item.tag == "li" => {
                                parted |= Self::parts(item);
                                code.push_str(&self.item(item).value(0));
                            }
                            Piece::Element(other) => {
                                code.push_str(&self.element(other, Within::Flow).value(0));
                            }
                        }
                    }
                    Node::Code(code)
                }
                Child::Element(other) => self.refuse(other, "a list holds `li`s alone"),
                Child::Text(_) => self.refuse(element, "a list holds `li`s alone"),
            });
        }
        let gap = gap(classes.gap());
        let list = self
            .library("list", "List", children)
            .set("mark", classes.mark())
            .set("size", classes.size().filter(|size| *size == "sm"))
            .flag("divided", parted)
            .set("gap", Some(gap).filter(|gap| *gap != "sm" && !parted));
        if classes.is_box() {
            self.card(vec![list.into()])
        } else {
            list.into()
        }
    }

    /// Whether a line parts the item `item` from the next.
    fn parts(item: &Element) -> bool {
        let classes = Classes::of(item.text("className").unwrap_or_default());
        classes.is_parted() && !classes.is_box()
    }

    /// One item of a list.
    fn item(&mut self, element: &Element) -> Node {
        let key = element.value("key").cloned();
        let line = is_line(&element.children);
        let classes = Classes::of(element.text("className").unwrap_or_default());
        let laid = classes.is_row() && element.children.len() > 1;
        let children = if line && !laid && !classes.is_box() {
            match self.text(element, Within::Line) {
                Node::Several(children) => children,
                node => vec![node],
            }
        } else {
            // The item's own layout is a holder's, inside the item.
            let inner = Element {
                tag: "div".to_owned(),
                attributes: element
                    .attributes
                    .iter()
                    .filter(|attribute| attribute.name != "key")
                    .cloned()
                    .collect(),
                ..element.clone()
            };
            vec![self.holder(&inner, Within::Flow)]
        };
        let mut built = self.library("list", "ListItem", children);
        built.line = line && !laid;
        built
            .with(key.map(|key| match key {
                Value::Text(text) => format!("key=\"{text}\""),
                Value::Code(code) => format!("key={{{code}}}"),
                Value::Set => "key".to_owned(),
            }))
            .into()
    }

    /// The library's card around `children`.
    fn card(&mut self, children: Vec<Node>) -> Node {
        let content = self.library("card", "CardContent", children);
        self.library("card", "Card", vec![content.into()]).into()
    }

    /// An element that only holds others: a field, a card, a row, a grid, a
    /// column, a line of text, or nothing at all around the one it holds.
    fn holder(&mut self, element: &Element, within: Within) -> Node {
        if let Some(field) = self.field(element) {
            return field;
        }
        let classes = self.classes(element);
        if element.children.is_empty() {
            return self.refuse(
                element,
                "it is drawn by its classes alone; put it in a component of its own, declared in this file",
            );
        }
        if element.text("role") == Some("alert") {
            return self.alert(element, &classes);
        }
        self.unread(element, &[]);
        if classes.is_box() {
            return self.boxed(element, &classes);
        }
        let node = self.placed(element, &classes, &element.children, within);
        if !classes.grows() || within == Within::Line {
            return node;
        }
        // It takes the room a row has left, so what follows stands at the end.
        match node {
            Node::Element(built) if built.name == "Stack" => built.flag("grow", true).into(),
            node => self
                .library("stack", "Stack", vec![node])
                .flag("grow", true)
                .into(),
        }
    }

    /// What `children` become, laid out as the `classes` of `element` say.
    fn placed(
        &mut self,
        element: &Element,
        classes: &Classes,
        children: &[Child],
        within: Within,
    ) -> Node {
        let laid = classes.is_row() || classes.has("grid") || classes.has("flex");
        if is_line(children) && !(laid && children.len() > 1) {
            return self.words(element, classes, children, within);
        }
        let distance = classes.gap().or_else(|| margin(children));
        let mut nodes = self.children(children, Within::Flow);
        if let Some(columns) = classes.columns() {
            return self
                .library("grid", "Grid", nodes)
                .with(Some(format!("columns={{{columns}}}")))
                .set("gap", Some(gap(distance)).filter(|gap| *gap != "md"))
                .into();
        }
        let repeated = matches!(children, [Child::Code(_)]) && classes.gap().is_some();
        if nodes.len() == 1 && !classes.is_row() && !repeated {
            return nodes.remove(0);
        }
        if classes.is_row() {
            return self
                .library("row", "Row", nodes)
                .set("gap", Some(gap(distance)).filter(|gap| *gap != "md"))
                .set("align", classes.align())
                .set("justify", classes.justify())
                .into();
        }
        self.library("stack", "Stack", nodes)
            .set("gap", Some(gap(distance)).filter(|gap| *gap != "md"))
            .into()
    }

    /// A box: the library's card, with a head when it begins with a heading.
    fn boxed(&mut self, element: &Element, classes: &Classes) -> Node {
        let (head, rest) = match element.children.split_first() {
            Some((Child::Element(first), rest)) => match head(first, rest) {
                Some(found) => found,
                None => (None, element.children.as_slice()),
            },
            _ => (None, element.children.as_slice()),
        };
        let mut children = Vec::new();
        if let Some(Head {
            title,
            about,
            beside,
            last,
        }) = head
        {
            let mut inner = vec![self.heading(title, Some("sm"))];
            if let Some(about) = about {
                self.classes(about);
                let words = self.children(&about.children, Within::Line);
                inner.push(self.library("card", "CardDescription", words).line().into());
            }
            if !beside.is_empty() {
                let nodes = self.children(beside, Within::Flow);
                let at = if last { 1 } else { inner.len() };
                inner.insert(at, self.library("card", "CardAction", nodes).into());
            }
            children.push(self.library("card", "CardHeader", inner).into());
        }
        if !rest.is_empty() {
            let inner = self.placed(element, classes, rest, Within::Flow);
            children.push(self.library("card", "CardContent", vec![inner]).into());
        }
        self.library("card", "Card", children)
            .flag("compact", classes.is_compact())
            .into()
    }

    /// An alert.
    fn alert(&mut self, element: &Element, classes: &Classes) -> Node {
        let red = matches!(classes.ground(), Ground::Red) || classes.tone() == Some("destructive");
        let (title, rest) = match element.children.split_first() {
            Some((Child::Element(first), rest)) if !rest.is_empty() && is_line(&first.children) => {
                (Some(first), rest)
            }
            _ => (None, element.children.as_slice()),
        };
        let mut children = Vec::new();
        if let Some(title) = title {
            self.classes(title);
            let words = self.children(&title.children, Within::Line);
            children.push(self.library("alert", "AlertTitle", words).line().into());
        }
        let line = is_line(rest);
        let within = if line { Within::Line } else { Within::Flow };
        let nodes = self.children(rest, within);
        let mut about = self.library("alert", "AlertDescription", nodes);
        about.line = line;
        children.push(about.into());
        self.library("alert", "Alert", children)
            .set("variant", red.then_some("destructive"))
            .into()
    }

    /// The field `element` is, when it holds a label and one control.
    fn field(&mut self, element: &Element) -> Option<Node> {
        let held = element.elements()?;
        let (label, control) = match held.as_slice() {
            [label, control]
                if label.tag == "label" && CONTROLS.contains(&control.tag.as_str()) =>
            {
                (*label, *control)
            }
            [control, label] if label.tag == "label" && is_checkbox(control) => (*label, *control),
            _ => return None,
        };
        let says = label.says()?.to_owned();
        for one in [element, label] {
            self.classes(one);
        }
        Some(self.control(control, Some(&says)))
    }

    /// A label: with the control it holds, or alone.
    fn label(&mut self, element: &Element) -> Node {
        self.classes(element);
        let mut words = None;
        let mut control = None;
        for child in &element.children {
            match child {
                Child::Text(text) => words = Some(text.trim().to_owned()),
                Child::Element(one) if CONTROLS.contains(&one.tag.as_str()) => control = Some(one),
                Child::Element(one) => words = one.says().map(str::to_owned).or(words),
                Child::Code(_) => {}
            }
        }
        if let (Some(words), Some(control)) = (words, control) {
            return self.control(control, Some(&words));
        }
        let children = self.children(&element.children, Within::Line);
        self.library("label", "Label", children)
            .line()
            .with(prop(element, "htmlFor"))
            .into()
    }

    /// The control `element` is, in a field when it has the label `label`.
    fn control(&mut self, element: &Element, label: Option<&str>) -> Node {
        self.classes(element);
        let read: Vec<&str> = KEPT
            .iter()
            .copied()
            .chain(["name", "value", "checked", "required"])
            .collect();
        self.unread(element, &read);
        let named = element
            .text("name")
            .or_else(|| element.text("id"))
            .map(str::to_owned);
        if label.is_none() && element.value("aria-label").is_none() && element.value("id").is_none()
        {
            return self.refuse(element, "a control has a label, or an `aria-label`");
        }
        // A value a draft sets is the one the field starts with.
        let starts = element
            .value("value")
            .map(|value| written("defaultValue", value))
            .or_else(|| {
                element
                    .value("checked")
                    .map(|value| written("defaultChecked", value))
            });
        let checkbox = is_checkbox(element);
        let mut props: Vec<String> = KEPT
            .iter()
            .filter(|name| match **name {
                "id" => label.is_none(),
                "type" => !checkbox,
                _ => true,
            })
            .filter_map(|name| prop(element, name))
            .chain(starts)
            .collect();
        let (file, name) = match element.tag.as_str() {
            "select" => ("select", "Select"),
            "textarea" => ("textarea", "Textarea"),
            _ if checkbox => ("checkbox", "Checkbox"),
            _ => ("input", "Input"),
        };
        let children = self.children(&element.children, Within::Flow);
        let Some(label) = label else {
            props.extend(prop(element, "name"));
            let mut built = self.library(file, name, children);
            built.props = props;
            return built.into();
        };
        let field = named.unwrap_or_else(|| field_name(label));
        let needed = element
            .value("required")
            .map(|_| "need=\"required\"".to_owned());
        let first = [format!("label=\"{label}\""), format!("name=\"{field}\"")];
        if name == "Input" {
            let mut built = self.library("field", "Field", Vec::new());
            built.props = first.into_iter().chain(needed).chain(props).collect();
            return built.into();
        }
        props.insert(0, "{...control}".to_owned());
        let mut inner = self.library(file, name, children);
        inner.props = props;
        let code = format!("(control) => {}", Node::from(inner).print(0));
        let mut built = self.library("field", "FieldFrame", vec![Node::Code(code)]);
        built.props = first.into_iter().chain(needed).collect();
        built.flag("inline", checkbox).into()
    }

    /// A choice of a select.
    fn option(&mut self, element: &Element) -> Node {
        self.classes(element);
        let children = self.children(&element.children, Within::Line);
        self.library("select", "SelectOption", children)
            .line()
            .with(prop(element, "value"))
            .into()
    }
}

/// The head of a box.
pub(crate) struct Head<'draft> {
    /// Its heading.
    pub(crate) title: &'draft Element,
    /// The line under the heading.
    pub(crate) about: Option<&'draft Element>,
    /// What stands beside them.
    pub(crate) beside: &'draft [Child],
    /// Whether the line is read after what stands beside the heading.
    pub(crate) last: bool,
}

/// What [`head`] finds: the head, and what comes after it.
type Found<'draft> = (Option<Head<'draft>>, &'draft [Child]);

/// The head of a box that begins with `first` and goes on with `rest`, and
/// what comes after it; none when it has no head.
fn head<'draft>(first: &'draft Element, rest: &'draft [Child]) -> Option<Found<'draft>> {
    let is_title = |tag: &str| matches!(tag, "h2" | "h3" | "h4" | "h5" | "h6");
    if let Some((title, about)) = titled(first, is_title) {
        let (about, rest) = match (about, rest.split_first()) {
            (None, Some((Child::Element(next), after)))
                if first.tag == title.tag && next.tag == "p" && is_quiet(next) =>
            {
                (Some(next), after)
            }
            (about, _) => (about, rest),
        };
        let head = Head {
            title,
            about,
            beside: &[],
            last: false,
        };
        return Some((Some(head), rest));
    }
    let classes = Classes::of(first.text("className").unwrap_or_default());
    let (Child::Element(left), beside) = first.children.split_first()? else {
        return None;
    };
    if !classes.is_row() || classes.is_box() {
        return None;
    }
    let (title, about) = titled(left, is_title)?;
    let after = about.is_none();
    let (about, rest) = match (about, rest.split_first()) {
        (None, Some((Child::Element(next), after))) if next.tag == "p" && is_quiet(next) => {
            (Some(next), after)
        }
        (about, _) => (about, rest),
    };
    let head = Head {
        title,
        about,
        beside,
        last: after,
    };
    Some((Some(head), rest))
}

/// Whether the paragraph `element` may stand under a heading as what it is
/// about: in no larger type than the text around it, and not heavy.
fn is_quiet(element: &Element) -> bool {
    let classes = Classes::of(element.text("className").unwrap_or_default());
    matches!(classes.size(), None | Some("sm" | "md")) && !classes.is_strong()
}

/// The heading `element` is, or the one it holds with at most a paragraph
/// after it. `is_title` says which tags are one.
pub(crate) fn titled(
    element: &Element,
    is_title: impl Fn(&str) -> bool,
) -> Option<(&Element, Option<&Element>)> {
    if is_title(&element.tag) {
        return Some((element, None));
    }
    if !HOLDERS.contains(&element.tag.as_str()) {
        return None;
    }
    match element.elements()?.as_slice() {
        [title] if is_title(&title.tag) => Some((title, None)),
        [title, about] if is_title(&title.tag) && about.tag == "p" => Some((title, Some(about))),
        _ => None,
    }
}

/// Whether `children` are one line: words, code that says some, and the
/// elements a line holds.
pub(crate) fn is_line(children: &[Child]) -> bool {
    !children.is_empty()
        && children.iter().all(|child| match child {
            Child::Text(_) => true,
            Child::Element(element) => is_inline(element),
            Child::Code(pieces) => pieces.iter().all(|piece| match piece {
                Piece::Text(_) => true,
                Piece::Element(element) => is_inline(element),
            }),
        })
}

/// Whether `element` is a part of a line.
fn is_inline(element: &Element) -> bool {
    (INLINE.contains(&element.tag.as_str())
        || matches!(element.tag.as_str(), "" | "Link" | "Badge"))
        && (is_line(&element.children) || element.children.is_empty())
}

/// Whether `element` is a box to tick.
fn is_checkbox(element: &Element) -> bool {
    element.tag == "input" && element.text("type") == Some("checkbox")
}

/// The widest margin between `children`.
fn margin(children: &[Child]) -> Option<f64> {
    children
        .iter()
        .filter_map(|child| match child {
            Child::Element(element) => {
                Classes::of(element.text("className").unwrap_or_default()).margin()
            }
            Child::Text(_) | Child::Code(_) => None,
        })
        .reduce(f64::max)
}

/// The attribute `name` of `element` as a prop.
fn prop(element: &Element, name: &str) -> Option<String> {
    element.value(name).map(|value| written(name, value))
}

/// The prop `name` with `value`.
fn written(name: &str, value: &Value) -> String {
    match value {
        Value::Set => name.to_owned(),
        Value::Text(text) => format!("{name}=\"{text}\""),
        Value::Code(code) => format!("{name}={{{code}}}"),
    }
}

/// The name a field with the label `label` posts under.
fn field_name(label: &str) -> String {
    let words: Vec<String> = label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    words.join("_")
}

/// What is said of the form `element`: the command that makes it.
fn form(element: &Element) -> String {
    let mut fields = Vec::new();
    gather(element, &mut fields);
    let fields: String = fields
        .iter()
        .map(|(name, kind)| format!(" --field {name}:{kind}"))
        .collect();
    format!(
        "a form comes from its own recipe, which answers it: `ignibyte make:form <Name>{fields}`"
    )
}

/// Each control under `element`, by the name and the type of field it is.
fn gather(element: &Element, out: &mut Vec<(String, &'static str)>) {
    if CONTROLS.contains(&element.tag.as_str()) {
        let name = element.text("name").or_else(|| element.text("id"));
        let name = name.map_or_else(|| format!("field{}", out.len() + 1), field_name);
        let kind = match (element.tag.as_str(), element.text("type")) {
            ("textarea", _) => "text",
            ("select", _) => "enum:<choice>,<choice>",
            (_, Some("checkbox")) => "bool=false",
            (_, Some("number")) => "integer",
            (_, Some("date")) => "date",
            (_, Some("datetime-local")) => "datetime",
            _ => "string",
        };
        out.push((name, kind));
    }
    for child in &element.children {
        if let Child::Element(inner) = child {
            gather(inner, out);
        }
    }
}
