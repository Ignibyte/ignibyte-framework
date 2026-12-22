//! The rules for what a page is worked by, and for its lists and tables:
//! links, buttons, labels and their controls.

use crate::classes::Classes;
use crate::draft::Child;
use crate::draft::Element;
use crate::placed::Given;
use crate::placed::Placed;
use crate::rules::OWN;
use crate::rules::Rules;
use crate::rules::Within;
use crate::words;
use crate::words::Part;

/// The controls of a field.
pub(crate) const CONTROLS: [&str; 3] = ["input", "select", "textarea"];

/// The attributes of a control its rule reads, beside those any element's does.
const READ: [&str; 9] = [
    "checked",
    "inputmode",
    "max",
    "min",
    "required",
    "placeholder",
    "rows",
    "selected",
    "step",
];

impl Rules<'_> {
    /// A link, drawn as a button when its classes do.
    pub(crate) fn link(&mut self, element: &Element, within: Within) -> Vec<Placed> {
        let classes = self.taken(element, &[]);
        if classes.is_button() {
            let Some(href) = self.href(element) else {
                return Vec::new();
            };
            let button = self.labeled(element, &classes);
            return button
                .map(|button| button.word("href", Some(&href)))
                .into_iter()
                .collect();
        }
        if !words::is_line(&element.children) {
            return self.refuse(
                element,
                format!("a link holds words, and this one holds more; {OWN}"),
            );
        }
        let whole = Element {
            tag: "span".to_owned(),
            attributes: Vec::new(),
            children: vec![Child::Element(element.clone())],
            ..element.clone()
        };
        self.line(&whole, &classes, &whole.children, within)
    }

    /// A button.
    pub(crate) fn button(&mut self, element: &Element) -> Vec<Placed> {
        let classes = self.taken(element, &["disabled"]);
        if element.value("disabled").is_some() {
            self.lose(
                element,
                "`disabled` is not kept: the library has no such button",
            );
        }
        self.labeled(element, &classes).into_iter().collect()
    }

    /// The library's button, as `classes` draw one, with the icon it opens with
    /// and what it says; none, with the reason told, when it says nothing or
    /// holds more than that.
    fn labeled(&mut self, element: &Element, classes: &Classes) -> Option<Placed> {
        let held: Vec<&Child> = element
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .collect();
        let icon_of = |child: Option<&&Child>| match child {
            Some(Child::Element(one)) => one.icon().map(str::to_owned),
            _ => None,
        };
        let icon = icon_of(held.first());
        let mut said = held.get(usize::from(icon.is_some())..).unwrap_or_default();
        if said.len() > 1
            && icon_of(said.last()).is_some()
            && let Some((_, before)) = said.split_last()
        {
            self.lose(element, "the icon after its words is not kept");
            said = before;
        }
        if let Some(says) = icon.as_deref().and_then(ignibyte_views::icons::refused) {
            self.refuse(element, says);
            return None;
        }
        let label = element.value("aria-label").unwrap_or_default();
        let says = if said.is_empty() {
            label.to_owned()
        } else {
            element.words()
        };
        if says.is_empty() {
            self.refuse(
                element,
                "a button says what it does: in words, or as the `aria-label` of one with an icon \
                 alone",
            );
            return None;
        }
        if !said.is_empty() && !words::is_line(said.iter().copied()) {
            self.refuse(
                element,
                format!("a button holds words, with an icon before them; {OWN}"),
            );
            return None;
        }
        let variant = classes.button();
        Some(
            Placed::new("Button")
                .says(&says)
                .word("variant", Some(variant).filter(|one| *one != "default"))
                .word("size", classes.is_small().then_some("sm"))
                .word("icon", icon.as_deref())
                .flag("wide", classes.is_wide())
                .flag("hidden_text", said.is_empty()),
        )
    }

    /// A list.
    pub(crate) fn list(&mut self, element: &Element) -> Vec<Placed> {
        let classes = self.taken(element, &[]);
        let Some(items) = element
            .only_elements()
            .filter(|all| all.iter().all(|one| one.tag == "li"))
        else {
            return self.refuse(element, "a list holds `li`s alone");
        };
        if items.is_empty() {
            return self.refuse(element, "the list is empty; write an item as it is to look");
        }
        let is_divided = classes.is_divided()
            || items
                .iter()
                .any(|item| Classes::of(item.class()).is_divided());
        let lines: Option<Vec<Given>> = items.iter().map(|item| self.item(item)).collect();
        let Some(lines) = lines else {
            // Items that are more than words stand in a column.
            let mut held = Vec::new();
            for item in items {
                let inner = Element {
                    tag: "div".to_owned(),
                    ..item.clone()
                };
                let nodes = self.element(&inner, Within::Flow);
                held.extend(match nodes.len() {
                    0 | 1 => nodes,
                    _ => vec![Placed::new("Stack").word("gap", Some("sm")).holding(nodes)],
                });
            }
            self.lose(
                element,
                "its items hold more than words, so it is drawn as a column and no list",
            );
            let distance = crate::classes::gap(classes.gap());
            let stack = Placed::new("Stack")
                .word("gap", Some(distance).filter(|gap| *gap != "md"))
                .flag("divided", is_divided);
            return vec![boxed(&classes, stack.holding(held))];
        };
        let list = Placed::new("List")
            .set("items", Some(Given::List(lines)))
            .word("mark", classes.mark())
            .flag("divided", is_divided);
        let list = match classes.size() {
            Some("sm") | None => list,
            Some(_) => {
                self.lose(element, "the size of its words is not kept");
                list
            }
        };
        vec![boxed(&classes, list)]
    }

    /// What the item `item` of a list says, with what stands at its line's end;
    /// none when it is more than that.
    fn item(&mut self, item: &Element) -> Option<Given> {
        let classes = Classes::of(item.class());
        if classes.is_box() || !words::is_line(&item.children) {
            return None;
        }
        let around = Part::default();
        if !classes.is_row() {
            let parts = self.parts(&item.children, &around);
            return Some(words::given(&parts));
        }
        let held = item.only_elements()?;
        match held.as_slice() {
            [left, right] if classes.justify() == Some("between") => {
                let mut side = |one: &Element| {
                    let parts = self.parts(&[Child::Element(one.clone())], &around);
                    words::given(&parts)
                };
                Some(Given::Named(vec![
                    ("says".to_owned(), side(left)),
                    ("end".to_owned(), side(right)),
                ]))
            }
            [one] => {
                let parts = self.parts(&[Child::Element((*one).clone())], &around);
                Some(words::given(&parts))
            }
            _ => None,
        }
    }

    /// A table, when each of its cells is a line of words.
    pub(crate) fn table(&mut self, element: &Element) -> Vec<Placed> {
        self.taken(element, &[]);
        let all = element.all();
        let rows_of = |part: &str| -> Vec<&Element> {
            all.iter()
                .filter(|one| one.tag == part)
                .flat_map(|one| one.elements().filter(|row| row.tag == "tr"))
                .collect()
        };
        let (heads, rows) = (rows_of("thead"), rows_of("tbody"));
        let [head] = heads.as_slice() else {
            return self.refuse(
                element,
                format!("a table has a `thead` of one row and a `tbody`; or {OWN}"),
            );
        };
        if let Some(odd) = all.iter().find(|one| {
            matches!(one.tag.as_str(), "tfoot" | "caption" | "colgroup")
                || one.value("colspan").is_some()
                || one.value("rowspan").is_some()
        }) {
            return self.refuse(
                odd,
                format!(
                    "the library's table has a row of headings and rows of as many cells; {OWN}"
                ),
            );
        }
        let mut columns = Vec::new();
        for one in head.elements() {
            let classes = self.classes(one);
            let label = Given::Text(one.words());
            columns.push(match classes.side() {
                None => label,
                Some(side) => Given::Named(vec![
                    ("text".to_owned(), label),
                    ("align".to_owned(), Given::Text(side.to_owned())),
                ]),
            });
        }
        let mut lines = Vec::new();
        for row in rows {
            let cells: Vec<&Element> = row.elements().collect();
            if cells.len() != columns.len() {
                return self.refuse(
                    row,
                    format!(
                        "the row has {} cells, and the table {} columns",
                        cells.len(),
                        columns.len()
                    ),
                );
            }
            let mut line = Vec::new();
            for cell in cells {
                if !cell.is_empty() && !words::is_line(&cell.children) {
                    return self.refuse(
                        cell,
                        format!("a cell holds a line of words, links and badges; {OWN}"),
                    );
                }
                let whole = Element {
                    tag: "span".to_owned(),
                    ..cell.clone()
                };
                let parts = self.parts(&[Child::Element(whole)], &Part::default());
                line.push(words::given(&parts));
            }
            lines.push(Given::List(line));
        }
        vec![
            Placed::new("Table")
                .set("columns", Some(Given::List(columns)))
                .set("rows", Some(Given::List(lines))),
        ]
    }

    /// The field `element` is, when it holds a label and the one control it is
    /// for.
    pub(crate) fn field(&mut self, element: &Element) -> Option<Vec<Placed>> {
        let held = element.only_elements()?;
        let (label, control) = match held.as_slice() {
            [label, control] if label.tag == "label" && is_control(control) => (*label, *control),
            [control, label] if label.tag == "label" && is_checkbox(control) => (*label, *control),
            _ => return None,
        };
        if Classes::of(element.class()).is_box() || label.elements().any(is_control) {
            return None;
        }
        for one in [element, label] {
            self.classes(one);
        }
        Some(self.control(control, Some(&label.words())))
    }

    /// A label: with the control it holds, or before the one it is for, which
    /// then says it.
    pub(crate) fn label(&mut self, element: &Element) -> Vec<Placed> {
        self.taken(element, &[]);
        let control = element
            .all()
            .into_iter()
            .skip(1)
            .find(|one| is_control(one));
        if let Some(control) = control {
            return self.control(control, Some(&element.words()));
        }
        let is_for = element
            .value("for")
            .is_some_and(|id| self.labels.contains_key(id));
        if is_for {
            return Vec::new();
        }
        self.refuse(
            element,
            "a label holds its control, or names the `id` of one in its `for`",
        )
    }

    /// The control `element` is, with the `label` around it or beside it, or the
    /// one that is for it.
    pub(crate) fn control(&mut self, element: &Element, label: Option<&str>) -> Vec<Placed> {
        self.taken(element, &READ);
        let named = element
            .value("id")
            .and_then(|id| self.labels.get(id).cloned());
        let Some(label) = label
            .map(str::to_owned)
            .or(named)
            .filter(|one| !one.is_empty())
        else {
            return self.refuse(
                element,
                "a control has a `label`, which the library draws over it or beside it",
            );
        };
        if element.value("placeholder").is_some() {
            self.lose(
                element,
                "its `placeholder` is not kept; its label says what it is for",
            );
        }
        let name = element
            .value("name")
            .or_else(|| element.value("id"))
            .map_or_else(|| field_name(&label), field_name);
        let placed = |component: &str| {
            Placed::new(component)
                .word("label", Some(&label))
                .word("name", Some(&name))
        };
        let value = element.value("value").filter(|value| !value.is_empty());
        let kind = element.value("type").unwrap_or("text");
        let field = match (element.tag.as_str(), kind) {
            ("select", _) => {
                let (choices, chosen) = choices(element);
                placed("Select")
                    .set("choices", Some(choices))
                    .word("value", chosen.as_deref())
            }
            ("textarea", _) => {
                let rows = match element
                    .value("rows")
                    .and_then(|rows| rows.parse::<i64>().ok())
                {
                    Some(..=4) => Some(3),
                    Some(9..) => Some(12),
                    _ => None,
                };
                let says = element.words();
                placed("Textarea")
                    .word("value", Some(says.as_str()).filter(|says| !says.is_empty()))
                    .number("rows", rows)
            }
            (_, "checkbox") => {
                let is_switch = element.value("role") == Some("switch")
                    || Classes::of(element.class()).has("toggle");
                placed(if is_switch { "Switch" } else { "Checkbox" })
                    .flag("checked", element.value("checked").is_some())
            }
            (_, "datetime-local") => placed("MomentInput"),
            (_, "number") => placed("Field")
                .word(
                    "digits",
                    Some(if element.value("step").is_some() {
                        "decimal"
                    } else {
                        "whole"
                    }),
                )
                .word("value", value),
            (_, "text" | "email" | "password" | "search" | "tel" | "url" | "date" | "time") => {
                placed("Field")
                    .word("type", Some(kind).filter(|kind| *kind != "text"))
                    .word("value", value)
            }
            _ => {
                return self.refuse(
                    element,
                    format!("the library has no field of the type `{kind}`; {OWN}"),
                );
            }
        };
        vec![field]
    }
}

/// `placed` in the library's card, when `classes` draw a box around it.
fn boxed(classes: &Classes, placed: Placed) -> Placed {
    if classes.is_box() {
        Placed::new("Card").holding(vec![placed])
    } else {
        placed
    }
}

/// Whether `element` is a control of a field.
fn is_control(element: &Element) -> bool {
    CONTROLS.contains(&element.tag.as_str())
}

/// Whether `element` is a box to tick.
fn is_checkbox(element: &Element) -> bool {
    element.tag == "input" && element.value("type") == Some("checkbox")
}

/// The choices of the select `element`, and the one that is chosen.
fn choices(element: &Element) -> (Given, Option<String>) {
    let options: Vec<&Element> = element
        .all()
        .into_iter()
        .filter(|one| one.tag == "option")
        .collect();
    let value = |one: &Element| {
        one.value("value")
            .map_or_else(|| one.words(), str::to_owned)
    };
    let chosen = options
        .iter()
        .find(|one| one.value("selected").is_some())
        .or_else(|| options.first())
        .map(|one| value(one));
    let all = options
        .iter()
        .map(|one| {
            Given::Named(vec![
                ("value".to_owned(), Given::Text(value(one))),
                ("label".to_owned(), Given::Text(one.words())),
            ])
        })
        .collect();
    (Given::List(all), chosen)
}

/// The name a field posts under, from `text`: its label, or the name or the id
/// the draft gives it.
pub(crate) fn field_name(text: &str) -> String {
    let words: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    words.join("_")
}

/// What is said of the form `element`: the command that makes it.
pub(crate) fn form(element: &Element) -> String {
    let fields: String = element
        .all()
        .into_iter()
        .filter(|one| is_control(one))
        .enumerate()
        .map(|(nth, one)| {
            let name = one.value("name").or_else(|| one.value("id"));
            let name = name.map_or_else(|| format!("field{}", nth + 1), field_name);
            let kind = match (one.tag.as_str(), one.value("type")) {
                ("textarea", _) => "text",
                ("select", _) => "enum:<choice>,<choice>",
                (_, Some("checkbox")) => "bool=false",
                (_, Some("number")) => "integer",
                (_, Some("date")) => "date",
                (_, Some("time")) => "time",
                (_, Some("datetime-local")) => "datetime",
                _ => "string",
            };
            format!(" --field {name}:{kind}")
        })
        .collect();
    format!(
        "a form comes from its own recipe, which answers it: `ignibyte make:form <Name>{fields}`"
    )
}
