//! The rebuild itself: a draft's text in, the page and its components out.

use std::collections::BTreeSet;

use crate::classes::Classes;
use crate::draft::Child;
use crate::draft::Draft;
use crate::draft::Element;
use crate::draft::Piece;
use crate::fault::Fault;
use crate::lift;
use crate::node::Built;
use crate::node::Node;
use crate::read;
use crate::rules::Rules;
use crate::rules::Within;
use crate::rules::titled;

/// The names the page's own file gives to other things.
const TAKEN: [&str; 36] = [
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
const ALLOWED: [&str; 3] = ["@/components/ui/", "@/components/app/", "@/types/"];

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
    /// The text of the page's file.
    pub page: String,
    /// The page's title, when it is words and no code.
    pub title: Option<String>,
    /// The components the page needs that the draft declared.
    pub parts: Vec<Part>,
    /// What of the draft the page does not keep, in the draft's order.
    pub lost: Vec<Fault>,
}

/// The top of a page.
#[derive(Debug, Default)]
struct Top {
    /// The layout's `title`, as a prop.
    title: String,
    /// The title's words.
    words: Option<String>,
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
    let words = top.words.clone();
    let layout = layout(&mut rules, top, width, body);
    Ok(Rebuilt {
        page: written(&rules, name, &kept, &draft.locals, &layout),
        title: words,
        parts,
        lost: rules.lost,
    })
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
            top.words = Some(text.trim().to_owned());
            top.title = format!("title=\"{}\"", text.trim().replace('"', "&quot;"));
        }
        [Child::Code(pieces)] => match Node::Code(pieces.iter().map(piece).collect()) {
            code @ Node::Code(_) => top.title = format!("title={}", code.print(0)),
            _ => rules.faults.push(untitled(title.line)),
        },
        _ => rules.faults.push(Fault::new(
            title.line,
            "the title is words alone, with no element in them",
        )),
    }
    if let Some(about) = about {
        if let Some(says) = about.says() {
            top.about = Some(format!("about=\"{}\"", says.replace('"', "&quot;")));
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

/// The text of `piece`, which holds no element in a title.
fn piece(piece: &Piece) -> String {
    match piece {
        Piece::Text(text) => text.clone(),
        Piece::Element(_) => String::new(),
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

/// The declarations the page's own code needs, as written.
fn kept(draft: &Draft, rules: &mut Rules) -> Vec<String> {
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
            out.push(comment.chain([one.text.clone()]).collect());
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

/// The layout around `body`.
fn layout(rules: &mut Rules, top: Top, width: Option<&'static str>, body: Vec<Node>) -> Node {
    let mut actions = top.actions;
    let action = match actions.len() {
        0 => None,
        1 => actions.pop(),
        _ => {
            rules.import("@/components/ui/row", "Row");
            Some(Built::new("Row", actions).set("gap", Some("sm")).into())
        }
    };
    Built::new("AppLayout", body)
        .with(Some(top.title))
        .with(top.about)
        .set("align", top.centered.then_some("center"))
        .set("width", width.filter(|width| *width != "normal"))
        .with(action.map(|action| format!("actions={{{}}}", action.value(2))))
        .into()
}

/// The page's file.
fn written(rules: &Rules, name: &str, kept: &[String], locals: &[String], layout: &Node) -> String {
    let mut text = format!(
        "// The `{name}` page. This page is the app's: `ignibyte make:page` wrote it once, from \
         its draft.\n\n"
    );
    let mut import = |module: &str, names: &BTreeSet<String>| {
        let kind = if module.starts_with("@/types/") {
            "import type"
        } else {
            "import"
        };
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        text.push_str(&format!(
            "{kind} {{ {} }} from '{module}';\n",
            names.join(", ")
        ));
    };
    for (module, names) in rules
        .imports
        .iter()
        .filter(|(module, _)| !module.starts_with("@/"))
    {
        import(module, names);
    }
    for (module, names) in rules
        .imports
        .iter()
        .filter(|(module, _)| module.starts_with("@/"))
    {
        import(module, names);
    }
    text.push_str("import AppLayout from '@/layouts/app-layout';\n\n");
    for one in kept {
        text.push_str(one);
        text.push_str("\n\n");
    }
    text.push_str(&format!("export default function {name}() {{\n"));
    for local in locals {
        text.push_str(&format!("    {local}\n"));
    }
    if !locals.is_empty() {
        text.push('\n');
    }
    text.push_str(&format!(
        "    return (\n        {}\n    );\n}}\n",
        layout.print(2)
    ));
    text
}
