//! The rebuild itself: a draft's text in, the page and its components out.

use std::collections::BTreeSet;

use crate::classes::Classes;
use crate::draft::Child;
use crate::draft::Draft;
use crate::draft::Element;
use crate::draft::Import;
use crate::fault::Fault;
use crate::icons;
use crate::lift;
use crate::node::Node;
use crate::read;
use crate::rules::Rules;
use crate::rules::Within;
use crate::rules::titled;

/// The names the page's own file gives to other things.
const TAKEN: [&str; 37] = [
    "Alert",
    "AlertDescription",
    "AlertTitle",
    "AppLayout",
    "Badge",
    "Button",
    "Card",
    "CardAction",
    "CardContent",
    "CardDescription",
    "CardHeader",
    "Checkbox",
    "Field",
    "FieldFrame",
    "Grid",
    "Heading",
    "Icon",
    "Input",
    "Label",
    "Link",
    "List",
    "ListItem",
    "Row",
    "Select",
    "SelectOption",
    "Stack",
    "Table",
    "TableBody",
    "TableCaption",
    "TableCell",
    "TableFooter",
    "TableHead",
    "TableHeader",
    "TableRow",
    "Text",
    "Textarea",
    "CardTitle",
];

/// What a page may import beside what the rules put in it.
const ALLOWED: [&str; 4] = ["@/components/ui/", "@/components/app/", "@/types/", ICONS];

/// The package a draft's icons are from, which every app has.
const ICONS: &str = "lucide-react";

/// What of that package is no icon, and a component may use: its types.
const ICON_TYPES: [&str; 2] = ["LucideIcon", "LucideProps"];

/// A component lifted out of a draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Its name, in Pascal case.
    pub name: String,
    /// What the comment above it says it is for, when there is one.
    pub about: Option<String>,
    /// Its file's text.
    pub text: String,
}

/// What a draft became.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rebuilt {
    /// The page's title.
    pub title: String,
    /// The line under it.
    pub about: Option<String>,
    /// Whether the two stand in the middle.
    pub centered: bool,
    /// The layout's width, when it is not the usual one.
    pub width: Option<&'static str>,
    /// What stands beside the title: the `actions` region.
    pub actions: Vec<Placed>,
    /// What stands under it: the `main` region.
    pub main: Vec<Placed>,
    /// The components the page needs that the app has not: those the draft
    /// declared, and one for each block of it that holds code.
    pub parts: Vec<Part>,
    /// What of the draft the page does not keep, in the draft's order.
    pub lost: Vec<Fault>,
}

/// A component of the page, with nothing in it that is code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Its name.
    pub component: String,
    /// Its props, in order.
    pub props: Vec<(String, Given)>,
    /// The text in it.
    pub text: Option<String>,
    /// The components in it.
    pub holds: Vec<Placed>,
}

/// A prop's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given {
    /// Text.
    Text(String),
    /// A whole number.
    Number(i64),
    /// Yes or no.
    Flag(bool),
}

/// The top of a page.
#[derive(Debug, Default)]
struct Top {
    /// The title's words.
    title: String,
    /// The line under it.
    about: Option<String>,
    /// Whether the two stand in the middle.
    centered: bool,
    /// What stands beside it.
    actions: Vec<Node>,
}

/// Rebuilds the draft `source` as the page `name`.
///
/// # Errors
///
/// Every [`Fault`] of it, in the order of its lines: what is not TSX, what a
/// page may not have, and what the library has no part for.
pub fn rebuild(source: &str, name: &str) -> Result<Rebuilt, Vec<Fault>> {
    let (draft, faults) = read::read(source);
    let Some(draft) = draft else {
        return Err(faults);
    };
    let mut rules = Rules {
        faults,
        ..Rules::default()
    };
    for one in &draft.stated {
        if one.is_component() {
            rules
                .components
                .insert(one.name.clone(), lift::module(&one.name));
        }
        if TAKEN.contains(&one.name.as_str()) || one.name == name {
            let says = format!(
                "`{}` is a name the page has already; give this one another",
                one.name
            );
            rules.faults.push(Fault::new(one.line, says));
        }
    }
    for import in &draft.imports {
        if import.module == ICONS {
            drawn(&mut rules, import);
        }
        if import.plain && import.module.starts_with("@/components/") {
            for name in &import.names {
                rules.components.insert(name.clone(), import.module.clone());
            }
        }
    }
    let (width, children) = peeled(&draft.root, &mut rules);
    let (top, rest) = top(&mut rules, &draft.root, &children);
    let body = rules.children(&rest, Within::Flow);
    let kept = kept(&draft, &mut rules);
    let parts = parts(&draft, &mut rules, name);
    if !rules.faults.is_empty() {
        rules.faults.sort();
        rules.faults.dedup();
        return Err(rules.faults);
    }
    rules.lost.sort();
    rules.lost.dedup();
    let mut lifter = Lifter {
        draft: &draft,
        rules: &rules,
        kept: &kept,
        page: name,
        parts,
    };
    let actions = lifter.placed(&top.actions);
    let main = lifter.placed(&body);
    let parts = lifter.parts;
    Ok(Rebuilt {
        title: top.title,
        about: top.about,
        centered: top.centered,
        width: width.filter(|width| *width != "normal"),
        actions,
        main,
        parts,
        lost: rules.lost,
    })
}

/// Takes each block of the page that holds code out, as a component.
struct Lifter<'page> {
    /// The draft.
    draft: &'page Draft,
    /// The rules, with what they imported.
    rules: &'page Rules,
    /// The declarations the page's own code needs, each with its name.
    kept: &'page [(String, String)],
    /// The page's name.
    page: &'page str,
    /// The components so far.
    parts: Vec<Part>,
}

impl Lifter<'_> {
    /// `nodes` as components alone: each one that holds code is a component of
    /// its own.
    fn placed(&mut self, nodes: &[Node]) -> Vec<Placed> {
        let mut out = Vec::new();
        // A block with no heading of its own is told by the one above it.
        let mut above = None;
        for node in nodes {
            if let Some(placed) = plain(node) {
                above = match placed.component.as_str() {
                    "Heading" => placed.text.clone(),
                    _ => None,
                };
                out.push(placed);
            } else {
                let heading = heading(node).or_else(|| above.take());
                out.push(self.lift(node, heading.as_deref()));
            }
        }
        out
    }

    /// The component that `node`, which stands under `heading`, becomes.
    fn lift(&mut self, node: &Node, heading: Option<&str>) -> Placed {
        let name = self.name(heading);
        let printed = match node {
            Node::Element(_) => node.print(2),
            other => other.value(2),
        };
        let mut uses = read::uses(&printed);
        // A constant of the page's head goes with what uses it, and may use
        // another above it.
        let mut locals: Vec<&str> = Vec::new();
        for local in self.draft.locals.iter().rev() {
            if bound(local).iter().any(|name| uses.contains(*name)) {
                uses.extend(read::uses(local));
                locals.insert(0, local);
            }
        }
        let stated = lift::needed(self.draft, &uses);
        for one in &stated {
            if !one.is_component() {
                uses.extend(one.uses.iter().cloned());
            }
        }
        let mut text = format!(
            "// The `{name}` component, from the draft of the page `{}`. This file is the app's: \
             `ignibyte make:page` wrote it once.\n\n",
            self.page
        );
        text.push_str(&imported(self.rules, &uses));
        for (other, declared) in self.kept {
            if stated.iter().any(|one| one.name == *other) {
                text.push_str(&format!("{declared}\n\n"));
            }
        }
        let about = match heading {
            Some(heading) => format!("\"{heading}\", on the page `{}`.", self.page),
            None => format!("A part of the page `{}`.", self.page),
        };
        text.push_str(&format!("/** {about} */\nfunction {name}() {{\n"));
        for local in &locals {
            text.push_str(&format!("    {local}\n"));
        }
        if !locals.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!(
            "    return (\n        {printed}\n    );\n}}\n\nexport {{ {name} }};\n"
        ));
        self.parts.push(Part {
            name: name.clone(),
            about: Some(about),
            text,
        });
        Placed {
            component: name,
            props: Vec::new(),
            text: None,
            holds: Vec::new(),
        }
    }

    /// A name no other component of the page has, from the `heading` of what
    /// it holds.
    fn name(&self, heading: Option<&str>) -> String {
        /// The longest name a component of the app's may have.
        const LONGEST: usize = 30;
        let words: String = heading
            .unwrap_or_default()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter_map(|word| {
                let mut letters = word.chars();
                let first = letters.next()?.to_ascii_uppercase();
                Some(std::iter::once(first).chain(letters).collect::<String>())
            })
            .collect();
        let taken = |name: &str| {
            TAKEN.contains(&name)
                || self.draft.stated.iter().any(|one| one.name == name)
                || self.parts.iter().any(|part| part.name == name)
        };
        let wanted = format!("{}{words}", self.page);
        if !words.is_empty() && wanted.len() <= LONGEST && !taken(&wanted) {
            return wanted;
        }
        let mut nth = 1;
        loop {
            let name = format!("{}Part{nth}", self.page);
            if !taken(&name) {
                return name;
            }
            nth += 1;
        }
    }
}

/// `node` with no code in it; none when it holds some, or text beside an
/// element.
fn plain(node: &Node) -> Option<Placed> {
    let Node::Element(built) = node else {
        return None;
    };
    if built.name.is_empty() {
        return None;
    }
    let props = built
        .props
        .iter()
        .map(|prop| given(prop))
        .collect::<Option<Vec<_>>>()?;
    let mut text = None;
    let mut holds = Vec::new();
    match built.children.as_slice() {
        [Node::Text(only)] => text = Some(only.trim().to_owned()),
        [Node::Several(nodes)] if matches!(nodes.as_slice(), [Node::Text(_)]) => {
            if let [Node::Text(only)] = nodes.as_slice() {
                text = Some(only.trim().to_owned());
            }
        }
        children => {
            holds = children.iter().map(plain).collect::<Option<Vec<_>>>()?;
        }
    }
    Some(Placed {
        component: built.name.clone(),
        props,
        text,
        holds,
    })
}

/// The prop `written`, when its value is no code but a number, `true` or
/// `false`.
fn given(written: &str) -> Option<(String, Given)> {
    let Some((name, value)) = written.split_once('=') else {
        return Some((written.to_owned(), Given::Flag(true)));
    };
    let value = if let Some(text) = value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        // A brace in text is a value's in a page's spec.
        if text.contains(['{', '}']) {
            return None;
        }
        Given::Text(text.to_owned())
    } else {
        let code = value.strip_prefix('{')?.strip_suffix('}')?.trim();
        match code {
            "true" => Given::Flag(true),
            "false" => Given::Flag(false),
            number => Given::Number(number.parse().ok()?),
        }
    };
    Some((name.to_owned(), value))
}

/// The words of the first heading in `node`, when they are words alone.
fn heading(node: &Node) -> Option<String> {
    match node {
        Node::Element(built) => {
            let titles = ["Heading", "CardTitle", "AlertTitle"].contains(&built.name.as_str());
            match built.children.as_slice() {
                [Node::Text(text)] if titles => Some(text.trim().to_owned()),
                children => children.iter().find_map(heading),
            }
        }
        Node::Several(nodes) => nodes.iter().find_map(heading),
        Node::Text(_) | Node::Code(_) => None,
    }
}

/// The names the constant `local` gives a value to.
fn bound(local: &str) -> Vec<&str> {
    local
        .trim_start()
        .strip_prefix("const ")
        .and_then(|rest| rest.split_once('='))
        .map(|(names, _)| {
            names
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// What stands in the page once the elements that only center it and give it
/// room are taken off, and the layout's width they ask for.
fn peeled(root: &Element, rules: &mut Rules) -> (Option<&'static str>, Vec<Child>) {
    let mut at = root;
    let mut width = None;
    loop {
        let classes = rules.classes(at);
        width = classes.width().or(width);
        match at.children.as_slice() {
            [Child::Element(only)]
                if matches!(
                    only.tag.as_str(),
                    "" | "div" | "main" | "section" | "article"
                ) && !Classes::of(only.text("className").unwrap_or_default()).is_box() =>
            {
                at = only;
            }
            _ => break,
        }
    }
    let mut out = Vec::new();
    for child in &at.children {
        match child {
            Child::Element(main) if main.tag == "main" => {
                width = rules.classes(main).width().or(width);
                out.extend(main.children.iter().cloned());
            }
            other => out.push(other.clone()),
        }
    }
    (width, out)
}

/// The page's top, and what stands under it.
fn top(rules: &mut Rules, root: &Element, children: &[Child]) -> (Top, Vec<Child>) {
    let is_title = |tag: &str| tag == "h1";
    let mut rest: Vec<Child> = Vec::new();
    let Some((Child::Element(first), after)) = children.split_first() else {
        rules.faults.push(untitled(root.line));
        return (Top::default(), rest);
    };
    let (title, about, beside) = if let Some((title, about)) = titled(first, is_title) {
        (title, about, Vec::new())
    } else {
        let held = first.children.split_first();
        let found = match held {
            Some((Child::Element(left), beside)) if is_holder(first) => {
                titled(left, is_title).map(|(title, about)| (title, about, beside))
            }
            _ => None,
        };
        let Some((title, about, beside)) = found else {
            rules.faults.push(untitled(first.line));
            return (Top::default(), rest);
        };
        if rules.classes(first).is_row() {
            (title, about, beside.to_vec())
        } else {
            rest.extend(beside.iter().cloned());
            (title, about, Vec::new())
        }
    };
    rest.extend(after.iter().cloned());
    let about = about.or_else(|| match rest.first() {
        Some(Child::Element(next)) if next.tag == "p" && beside.is_empty() => {
            next.says().map(|_| next)
        }
        _ => None,
    });
    let about = about.cloned();
    let from_rest = matches!(
        (&about, rest.first()),
        (Some(about), Some(Child::Element(next))) if about.line == next.line && about.tag == next.tag
    );
    let mut top = Top {
        centered: [first, title]
            .iter()
            .any(|one| rules.classes(one).side() == Some("center")),
        ..Top::default()
    };
    match title.children.as_slice() {
        [Child::Text(text)] => {
            text.trim().clone_into(&mut top.title);
        }
        _ => rules.faults.push(Fault::new(
            title.line,
            "the title is words alone, with no element and no code in them",
        )),
    }
    if let Some(about) = about {
        if let Some(says) = about.says() {
            top.about = Some(says.to_owned());
            if from_rest {
                rest.remove(0);
            }
        } else if !from_rest {
            rest.insert(0, Child::Element(about));
        }
    }
    top.actions = rules.children(&beside, Within::Flow);
    (top, rest)
}

/// Has `rules` draw each icon of `import`, and refuses one the set has not.
fn drawn(rules: &mut Rules, import: &Import) {
    if !import.plain {
        let says = format!("import each icon from `{ICONS}` by its own name, with no `as`");
        rules.faults.push(Fault::new(import.line, says));
        return;
    }
    for name in &import.names {
        if let Some(icon) = icons::drawn(name) {
            rules.icons.insert(name.clone(), icon);
        } else if !ICON_TYPES.contains(&name.as_str()) {
            let says = format!(
                "`{name}` is no icon of `{ICONS}`; https://lucide.dev/icons shows them all"
            );
            rules.faults.push(Fault::new(import.line, says));
        }
    }
}

/// Whether `element` only holds others.
fn is_holder(element: &Element) -> bool {
    matches!(element.tag.as_str(), "" | "div" | "header" | "section")
}

/// What is said of a page that does not begin with its title.
fn untitled(line: usize) -> Fault {
    Fault::new(
        line,
        "a page begins with its title: an `h1`, alone or first in its block, with at most one \
         paragraph under it and its actions beside it",
    )
}

/// The declarations the page's own code needs, each with its name and as
/// written.
fn kept(draft: &Draft, rules: &mut Rules) -> Vec<(String, String)> {
    let needed = lift::needed(draft, &draft.uses);
    for (import, names) in lift::imported(draft, &draft.uses, &needed) {
        let allowed = import.plain
            && ALLOWED
                .iter()
                .any(|module| import.module.starts_with(module));
        if allowed {
            for name in names {
                rules.import(&import.module, &name);
            }
        } else {
            let says = format!(
                "a page imports nothing from `{}`; put what uses `{}` in a component of its own, declared in this file",
                import.module,
                names.join("`, `")
            );
            rules.faults.push(Fault::new(import.line, says));
        }
    }
    let mut out = Vec::new();
    for one in needed {
        if one.is_component() {
            let says = format!(
                "`{}` is a component, and is used as a value; write it as an element",
                one.name
            );
            rules.faults.push(Fault::new(one.line, says));
        } else {
            let comment = one.comment.iter().map(|text| format!("{text}\n"));
            out.push((
                one.name.clone(),
                comment.chain([one.text.clone()]).collect(),
            ));
        }
    }
    out
}

/// The draft's components that the page holds, and those they hold.
fn parts(draft: &Draft, rules: &mut Rules, page: &str) -> Vec<Part> {
    let mut named: BTreeSet<String> = rules.imports.values().flatten().cloned().collect();
    loop {
        let more: Vec<String> = draft
            .stated
            .iter()
            .filter(|one| one.is_component() && named.contains(&one.name))
            .flat_map(|one| lift::needed(draft, &one.uses))
            .filter(|one| one.is_component() && !named.contains(&one.name))
            .map(|one| one.name.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        named.extend(more);
    }
    let mut out = Vec::new();
    for one in &draft.stated {
        if !one.is_component() || !named.contains(&one.name) {
            continue;
        }
        match lift::component(draft, one, page) {
            Ok(text) => out.push(Part {
                name: one.name.clone(),
                about: one.about(),
                text,
            }),
            Err(faults) => rules.faults.extend(faults),
        }
    }
    out
}

/// The lines that import those of `uses` that the rules did, Inertia's first.
fn imported(rules: &Rules, uses: &BTreeSet<String>) -> String {
    let (own, others): (Vec<_>, Vec<_>) = rules
        .imports
        .iter()
        .partition(|(module, _)| module.starts_with("@/"));
    let mut out = String::new();
    for (module, names) in others.into_iter().chain(own) {
        let names: Vec<&str> = names
            .iter()
            .filter(|name| uses.contains(*name))
            .map(String::as_str)
            .collect();
        if names.is_empty() {
            continue;
        }
        let kind = if module.starts_with("@/types/") {
            "import type"
        } else {
            "import"
        };
        out.push_str(&format!(
            "{kind} {{ {} }} from '{module}';\n",
            names.join(", ")
        ));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}
