//! The rules for what opens, for what is shown one part at a time, and for the
//! small pieces that stand for a person, a number or a wait.

use crate::classes::Classes;
use crate::draft::Child;
use crate::draft::Element;
use crate::placed::Given;
use crate::placed::Placed;
use crate::rules::HEADINGS;
use crate::rules::OWN;
use crate::rules::Rules;
use crate::rules::Within;
use crate::rules::titled;
use crate::words;

/// The attributes of a button that opens something, each with the id of what it
/// opens.
const OPENS: [&str; 2] = ["commandfor", "popovertarget"];

/// The attributes these rules read, beside those any element's does.
const READ: [&str; 18] = [
    "alt",
    "aria-controls",
    "aria-current",
    "aria-describedby",
    "aria-expanded",
    "aria-haspopup",
    "aria-labelledby",
    "aria-selected",
    "closedby",
    "command",
    "commandfor",
    "height",
    "popover",
    "popovertarget",
    "src",
    "tabindex",
    "width",
    "method",
];

/// What parts a breadcrumb's pages.
const PARTS: [&str; 5] = ["/", ">", "›", "»", "→"];

/// The id of what `element`, a button, opens.
pub(crate) fn opens(element: &Element) -> Option<&str> {
    OPENS
        .iter()
        .find_map(|name| element.value(name))
        .filter(|_| element.tag == "button")
}

impl Rules<'_> {
    /// The library's piece that `element` is, when it is marked or drawn as one.
    pub(crate) fn piece(&mut self, element: &Element) -> Option<Vec<Placed>> {
        if let Some(id) = opens(element) {
            return Some(self.opener(element, id));
        }
        let is_opened = element.tag == "dialog" || element.value("popover").is_some();
        if is_opened {
            let id = element.value("id").unwrap_or_default();
            if self.opened.contains_key(id) {
                // The button that opens it draws it.
                return Some(Vec::new());
            }
            return Some(self.refuse(
                element,
                "nothing opens it: give it an `id`, and the button that opens it that id in \
                 `commandfor` for a `dialog`, or in `popovertarget`",
            ));
        }
        if is_breadcrumb(element) {
            return Some(self.breadcrumb(element));
        }
        if let Some(tabs) = element
            .elements()
            .find(|one| one.value("role") == Some("tablist"))
        {
            return Some(self.tabs(element, tabs));
        }
        let classes = Classes::of(element.class());
        if classes.is_waiting() {
            return Some(self.skeleton(element));
        }
        if classes.is_disc() {
            return self.avatar(element, &classes);
        }
        self.stat(element, &classes)
    }

    /// What the button `element` opens, which has the id `id`, with the button.
    fn opener(&mut self, element: &Element, id: &str) -> Vec<Placed> {
        let Some(opened) = self.opened.get(id).cloned() else {
            return self.refuse(
                element,
                format!("nothing has the id `{id}`, which it opens"),
            );
        };
        let classes = self.taken(element, &READ);
        let label = element.value("aria-label");
        let label = label.map_or_else(|| element.words(), str::to_owned);
        if label.is_empty() {
            return self.refuse(
                element,
                "a button says what it does: in words, or as its `aria-label`",
            );
        }
        self.taken(&opened, &READ);
        let name = crate::controls::field_name(id);
        if opened.tag == "dialog" {
            return self.dialog(&opened, &label, &name, &classes);
        }
        if words::is_line(&opened.children) {
            let text = opened.words();
            return vec![
                Placed::new("Tooltip")
                    .word("label", Some(&label))
                    .word("text", Some(&text))
                    .word("name", Some(&name)),
            ];
        }
        let icon = element.elements().find_map(Element::icon);
        let is_hidden = element.words().is_empty();
        self.menu(&opened)
            .map(|items| {
                Placed::new("Menu")
                    .word("label", Some(&label))
                    .word("name", Some(&name))
                    .set("items", Some(items))
                    .word("icon", icon)
                    .flag("hidden_text", is_hidden)
            })
            .into_iter()
            .collect()
    }

    /// The dialog `opened`, which a button that says `opens` opens: one that
    /// asks, when all it holds is words and the form that answers.
    fn dialog(
        &mut self,
        opened: &Element,
        opens: &str,
        name: &str,
        classes: &Classes,
    ) -> Vec<Placed> {
        let inner = peeled(opened);
        let held: Vec<Child> = inner
            .children
            .iter()
            .filter(|child| !child.is_blank() && !closes(child))
            .cloned()
            .collect();
        let top = held.split_first().and_then(|(first, rest)| match first {
            Child::Element(one) => titled(one, |tag| tag == "h1" || HEADINGS.contains(&tag))
                .map(|(title, about)| (title.words(), about.map(Element::words), rest)),
            Child::Text(_) => None,
        });
        let Some((title, about, rest)) = top else {
            return self.refuse(opened, "a `dialog` begins with a heading, which names it");
        };
        let (about, rest) = match (about, rest.split_first()) {
            (None, Some((Child::Element(next), after)))
                if next.tag == "p" && words::is_line(&next.children) =>
            {
                (Some(next.words()), after)
            }
            (about, _) => (about, rest),
        };
        let forms: Vec<&Element> = inner.all().into_iter().filter(|one| is_sent(one)).collect();
        if let ([form], Some(about)) = (forms.as_slice(), about.as_deref()) {
            let Some(action) = form.value("action").map(str::to_owned) else {
                return self.refuse(form, "the form says in `action` where the answer is posted");
            };
            let method = form
                .all()
                .into_iter()
                .find(|one| one.value("name") == Some("_method"))
                .and_then(|one| one.value("value"))
                .map(str::to_ascii_lowercase)
                .filter(|method| ["put", "delete"].contains(&method.as_str()));
            let confirms = form
                .all()
                .into_iter()
                .find(|one| one.tag == "button")
                .map(Element::words)
                .filter(|says| says != opens);
            let confirm = Placed::new("Confirm")
                .word("opens", Some(opens))
                .word("title", Some(&title))
                .word("about", Some(about))
                .word("action", Some(&action))
                .word("name", Some(name))
                .word("method", method.as_deref())
                .word("confirms", confirms.as_deref());
            let is_destructive = classes.button() == "destructive";
            return vec![if is_destructive {
                confirm
            } else {
                confirm.set("destructive", Some(Given::Flag(false)))
            }];
        }
        let variant = match classes.button() {
            "link" => "ghost",
            variant => variant,
        };
        let held = self.children(rest, Within::Flow);
        vec![
            Placed::new("Dialog")
                .word("opens", Some(opens))
                .word("title", Some(&title))
                .word("name", Some(name))
                .word("about", about.as_deref())
                .word("variant", Some(variant).filter(|one| *one != "outline"))
                .holding(held),
        ]
    }

    /// The items of the menu `opened`: its links, and its forms of one button.
    fn menu(&mut self, opened: &Element) -> Option<Given> {
        let mut items = Vec::new();
        let all = opened.all();
        for one in &all {
            let is_posted = is_sent(one);
            if one.tag != "a" && !is_posted {
                continue;
            }
            let (key, place) = if is_posted {
                ("action", one.value("action").map(str::to_owned))
            } else {
                ("href", self.href(one))
            };
            let place = place?;
            let icon = one.all().into_iter().find_map(Element::icon);
            let is_bad = one
                .all()
                .iter()
                .any(|part| Classes::of(part.class()).tone() == Some("destructive"));
            let mut item = vec![
                ("label".to_owned(), Given::Text(one.words())),
                (key.to_owned(), Given::Text(place)),
            ];
            item.extend(icon.map(|icon| ("icon".to_owned(), Given::Text(icon.to_owned()))));
            if is_bad {
                item.push(("destructive".to_owned(), Given::Flag(true)));
            }
            items.push(Given::Named(item));
        }
        if items.is_empty() {
            self.refuse(
                opened,
                format!("a menu holds links, and forms of one button; {OWN}"),
            );
            return None;
        }
        Some(Given::List(items))
    }

    /// The breadcrumb `element` is.
    fn breadcrumb(&mut self, element: &Element) -> Vec<Placed> {
        self.taken(element, &READ);
        let mut items = Vec::new();
        for one in steps(element) {
            let link = one.all().into_iter().find(|inner| inner.tag == "a");
            let says = Given::Text(one.words());
            items.push(match link.and_then(|link| self.href(link)) {
                Some(href) => Given::Named(vec![
                    ("text".to_owned(), says),
                    ("href".to_owned(), Given::Text(href)),
                ]),
                None => says,
            });
        }
        vec![Placed::new("Breadcrumb").set("items", Some(Given::List(items)))]
    }

    /// The parts that `list`, in `element`, has a tab for each of.
    fn tabs(&mut self, element: &Element, list: &Element) -> Vec<Placed> {
        self.taken(element, &READ);
        self.taken(list, &READ);
        let label = list.value("aria-label").unwrap_or("Parts").to_owned();
        let group = crate::controls::field_name(&label);
        let tabs: Vec<&Element> = list
            .all()
            .into_iter()
            .filter(|one| one.value("role") == Some("tab"))
            .collect();
        let panels: Vec<&Element> = element
            .elements()
            .filter(|one| one.value("role") == Some("tabpanel"))
            .collect();
        let others = element
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .count();
        if tabs.is_empty() || tabs.len() != panels.len() || others != panels.len() + 1 {
            return self.refuse(
                element,
                "tabs are a `role=\"tablist\"` with a `role=\"tab\"` for each `role=\"tabpanel\"` \
                 beside it, and nothing else",
            );
        }
        let mut held = Vec::new();
        for (nth, (tab, panel)) in tabs.iter().zip(panels).enumerate() {
            let is_first = tabs
                .iter()
                .all(|one| one.value("aria-selected") != Some("true"))
                && nth == 0;
            let is_selected = is_first || tab.value("aria-selected") == Some("true");
            self.taken(panel, &READ);
            let inside = self.children(&panel.children, Within::Flow);
            held.push(
                Placed::new("Tab")
                    .word("title", Some(&tab.words()))
                    .word("group", Some(&group))
                    .flag("selected", is_selected)
                    .holding(inside),
            );
        }
        vec![
            Placed::new("Tabs")
                .word("label", Some(&label))
                .holding(held),
        ]
    }

    /// How far along something is, as the `progress` `element` says.
    pub(crate) fn progress(&mut self, element: &Element) -> Vec<Placed> {
        let classes = self.taken(element, &["max"]);
        let Some(label) = element.value("aria-label") else {
            return self.refuse(
                element,
                "a `progress` says in its `aria-label` what it is of",
            );
        };
        let number = |name: &str| {
            element
                .value(name)
                .and_then(|value| value.parse::<i64>().ok())
        };
        let Some(value) = number("value") else {
            return self.refuse(element, "a `progress` has a whole number as its `value`");
        };
        vec![
            Placed::new("Progress")
                .word("label", Some(label))
                .number("value", Some(value))
                .number("max", number("max").filter(|max| *max != 100))
                .word("tone", classes.state()),
        ]
    }

    /// The shape of what is on its way that `element` is.
    fn skeleton(&mut self, element: &Element) -> Vec<Placed> {
        self.classes(element);
        let all = element.all();
        let lines = all.iter().filter(|one| one.is_empty()).count();
        let lines = i64::try_from(lines).unwrap_or(i64::MAX);
        let label = element.value("aria-label");
        vec![
            Placed::new("Skeleton")
                .number("lines", Some(lines).filter(|lines| *lines != 3))
                .word("label", label.filter(|label| *label != "Loading")),
        ]
    }

    /// The person `element`, a disc with `classes`, stands for; none when it is no
    /// picture and no initials.
    fn avatar(&mut self, element: &Element, classes: &Classes) -> Option<Vec<Placed>> {
        let picture = element.all().into_iter().find(|one| one.tag == "img");
        let says = element.words();
        let is_initials =
            (1..=3).contains(&says.chars().count()) && says.chars().all(char::is_uppercase);
        if picture.is_none() && !is_initials {
            return None;
        }
        self.taken(element, &READ);
        let named = [element.value("aria-label"), element.value("title")];
        let name = picture
            .and_then(|picture| picture.value("alt"))
            .into_iter()
            .chain(named.into_iter().flatten())
            .find(|name| !name.is_empty());
        let Some(name) = name else {
            return Some(self.refuse(
                element,
                "it does not say who it is: give a picture an `alt`, or initials an `aria-label`, \
                 with their name",
            ));
        };
        let src = picture.and_then(|picture| picture.value("src"));
        Some(vec![
            Placed::new("Avatar")
                .word("name", Some(name))
                .word("src", src)
                .word("size", classes.disc().filter(|size| *size != "md")),
        ])
    }

    /// The number that matters `element`, a box with `classes`, shows: a line that
    /// names it, the number in large type, and at most one line under it.
    fn stat(&mut self, element: &Element, classes: &Classes) -> Option<Vec<Placed>> {
        if !classes.is_box() || classes.columns().is_some() || classes.is_row() {
            return None;
        }
        let held = element.only_elements()?;
        let (first, value, note) = match held.as_slice() {
            [first, value] => (*first, *value, None),
            [first, value, note] => (*first, *value, Some(*note)),
            _ => return None,
        };
        let large = Classes::of(value.class());
        let is_large = matches!(large.size(), Some("xl" | "2xl")) && large.is_strong();
        let is_named = !first
            .all()
            .iter()
            .any(|one| HEADINGS.contains(&one.tag.as_str()));
        let icon = first.all().into_iter().find_map(Element::icon);
        let parts = first.elements().filter(|one| one.icon().is_none()).count();
        let is_line = words::is_line(&first.children) || (icon.is_some() && parts <= 1);
        if !is_large
            || !is_named
            || !is_line
            || !words::is_line(&value.children)
            || note.is_some_and(|note| !words::is_line(&note.children))
        {
            return None;
        }
        self.classes(element);
        let link = first.all().into_iter().find(|one| one.tag == "a");
        let href = link.and_then(|link| self.href(link));
        let tone = note.and_then(|note| Classes::of(note.class()).said());
        Some(vec![
            Placed::new("Stat")
                .word("label", Some(&first.words()))
                .word("value", Some(&value.words()))
                .word("note", note.map(Element::words).as_deref())
                .word("tone", tone)
                .word("icon", icon)
                .word("href", href.as_deref()),
        ])
    }
}

/// Whether `element` is a form that is sent somewhere.
fn is_sent(element: &Element) -> bool {
    element.tag == "form" && element.value("method") != Some("dialog")
}

/// Whether `child` only closes the dialog it stands in, which the library's does
/// by itself.
fn closes(child: &Child) -> bool {
    match child {
        Child::Element(one) => {
            (one.tag == "form" && one.value("method") == Some("dialog"))
                || (one.tag == "button" && one.value("command") == Some("close"))
        }
        Child::Text(_) => false,
    }
}

/// `element`, or the one element it holds, as far in as there is one alone that
/// only holds others.
fn peeled(element: &Element) -> &Element {
    match element.only_elements().as_deref() {
        Some([one]) if ["div", "section", "article"].contains(&one.tag.as_str()) => peeled(one),
        _ => element,
    }
}

/// Whether `element` says it is a breadcrumb.
fn is_breadcrumb(element: &Element) -> bool {
    let says = element.value("aria-label").unwrap_or_default();
    (element.tag == "nav" && says.to_ascii_lowercase().contains("breadcrumb"))
        || Classes::of(element.class()).has("breadcrumbs")
}

/// The steps of the breadcrumb `element`, without what parts them.
fn steps(element: &Element) -> Vec<&Element> {
    let inner = element.all();
    let items: Vec<&Element> = inner
        .iter()
        .copied()
        .filter(|one| one.tag == "li")
        .collect();
    let steps = if items.is_empty() {
        peeled(element).elements().collect()
    } else {
        items
    };
    steps
        .into_iter()
        .filter(|one| {
            let says = one.words();
            !says.is_empty() && !PARTS.contains(&says.as_str())
        })
        .collect()
}

/// The title of the page in the breadcrumb that is all `element` holds, when the
/// page's `h1` is its last step.
pub(crate) fn crumbed(element: &Element) -> Option<&Element> {
    let crumb = peeled(element);
    let crumb = [element, crumb]
        .into_iter()
        .find(|one| is_breadcrumb(one))?;
    crumb
        .all()
        .into_iter()
        .find(|one| one.tag == "h1" && words::is_line(&one.children))
}
