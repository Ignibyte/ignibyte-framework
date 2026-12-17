//! The rebuild itself: a draft's text in, the page and its components out.

use std::collections::BTreeMap;

use crate::classes::Classes;
use crate::controls::CONTROLS;
use crate::draft::Child;
use crate::draft::Element;
use crate::fault::Fault;
use crate::own;
use crate::own::Own;
use crate::pieces;
use crate::placed::Placed;
use crate::read;
use crate::rules::Rules;
use crate::rules::Within;
use crate::rules::titled;

/// The elements taken off when all they do is give the page its room.
const AROUND: [&str; 6] = ["", "article", "body", "div", "main", "section"];

/// What a draft became.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rebuilt {
    /// The page's title.
    pub title: String,
    /// The line under it.
    pub about: Option<String>,
    /// Whether the two stand in the middle.
    pub is_centered: bool,
    /// The layout's width, when it is not the usual one.
    pub width: Option<&'static str>,
    /// What stands beside the title: the `actions` region.
    pub actions: Vec<Placed>,
    /// What stands under it: the `main` region.
    pub main: Vec<Placed>,
    /// The components the page needs that the app's library has not.
    pub own: Vec<Own>,
    /// What of the draft the page does not keep, in the draft's order.
    pub lost: Vec<Fault>,
}

/// The top of a page.
#[derive(Debug, Default)]
struct Top {
    /// The title's words.
    title: String,
    /// The line under it.
    about: Option<String>,
    /// Whether the two stand in the middle.
    is_centered: bool,
    /// What stands beside it.
    actions: Vec<Placed>,
}

/// Rebuilds the draft `text`.
///
/// # Errors
///
/// Every [`Fault`] of it, in the order of its lines: what is not HTML, what a
/// page may not have, and what the library has no component for.
pub fn rebuild(text: &str) -> Result<Rebuilt, Vec<Fault>> {
    let draft = read::read(text);
    let mut rules = Rules {
        text,
        dropped: draft.dropped,
        labels: labels(&draft.root),
        opened: opened(&draft.root),
        own: Vec::new(),
        faults: draft.faults,
        lost: draft.lost,
    };
    let (width, children) = peeled(&draft.root, &mut rules);
    let (top, rest) = top(&mut rules, &draft.root, &children);
    let main = rules.children(&rest, Within::Flow);
    if main.is_empty() && rules.faults.is_empty() {
        let says = "the page has a title and nothing under it";
        rules.faults.push(Fault::new(draft.root.line, says));
    }
    for one in &draft.root.all() {
        // A brace in a text is a value's in a page's spec.
        let has_brace = one
            .children
            .iter()
            .any(|child| matches!(child, Child::Text(text) if text.contains(['{', '}'])));
        if has_brace {
            let says = "a brace in its words: a page's spec reads a value's name there; write it \
                        without one";
            rules.faults.push(Fault::new(one.line, says));
        }
    }
    let Rules {
        own,
        mut faults,
        mut lost,
        ..
    } = rules;
    if !faults.is_empty() {
        faults.sort();
        faults.dedup();
        return Err(faults);
    }
    lost.sort();
    lost.dedup();
    Ok(Rebuilt {
        title: top.title,
        about: top.about,
        is_centered: top.is_centered,
        width: width.filter(|width| *width != "normal"),
        actions: top.actions,
        main,
        own,
        lost,
    })
}

/// The `body` of the draft `text` as a browser is to draw it: with each icon
/// drawn, and no script and no style of its own.
#[must_use]
pub fn drawable(text: &str) -> String {
    let draft = read::read(text);
    let mut cuts: Vec<_> = draft
        .dropped
        .into_iter()
        .map(|place| (place, String::new()))
        .collect();
    for one in draft.root.all() {
        let Some(name) = one.icon().filter(|_| one.tag != "svg") else {
            continue;
        };
        let drawing = ignibyte_views::icons::drawing(name).unwrap_or_default();
        let class = one.class().replace('"', "");
        cuts.push((
            one.place.clone(),
            format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 \
                 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" class=\"{class}\">\
                 {drawing}</svg>"
            ),
        ));
    }
    let body = own::cut(text, &draft.root.place, cuts);
    if draft.root.tag == "body" {
        body
    } else {
        format!("<body>{body}</body>")
    }
}

/// What each label in `root` says, by the id of the control in `root` it is for.
fn labels(root: &Element) -> BTreeMap<String, String> {
    let all = root.all();
    all.iter()
        .filter(|one| one.tag == "label")
        .filter_map(|one| Some((one.value("for")?, one.words())))
        .filter(|(id, _)| {
            all.iter()
                .any(|one| CONTROLS.contains(&one.tag.as_str()) && one.value("id") == Some(id))
        })
        .map(|(id, says)| (id.to_owned(), says))
        .collect()
}

/// What a button in `root` opens, by its id.
fn opened(root: &Element) -> BTreeMap<String, Element> {
    let all = root.all();
    let ids: Vec<&str> = all.iter().filter_map(|one| pieces::opens(one)).collect();
    all.iter()
        .filter_map(|one| Some((one.value("id")?, *one)))
        .filter(|(id, _)| ids.contains(id))
        .map(|(id, one)| (id.to_owned(), one.clone()))
        .collect()
}

/// What stands in the page once the elements that only center it and give it
/// room are taken off, and the layout's width they ask for.
fn peeled(root: &Element, rules: &mut Rules<'_>) -> (Option<&'static str>, Vec<Child>) {
    let mut at = root;
    let mut width = None;
    loop {
        let classes = rules.classes(at);
        width = classes.width().or(width);
        let held: Vec<&Child> = at
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .collect();
        match held.as_slice() {
            [Child::Element(only)]
                if AROUND.contains(&only.tag.as_str())
                    && only.value(own::NAME).is_none()
                    && !Classes::of(only.class()).is_box() =>
            {
                at = only;
            }
            _ => break,
        }
    }
    let mut out = Vec::new();
    for child in at.children.iter().filter(|child| !child.is_blank()) {
        match child {
            Child::Element(main) if main.tag == "main" => {
                width = rules.classes(main).width().or(width);
                let held = main.children.iter().filter(|child| !child.is_blank());
                out.extend(held.cloned());
            }
            other => out.push(other.clone()),
        }
    }
    (width, out)
}

/// The page's top, and what stands under it. `children` have no white space
/// among them.
fn top(rules: &mut Rules<'_>, root: &Element, children: &[Child]) -> (Top, Vec<Child>) {
    let is_title = |tag: &str| tag == "h1";
    let mut rest: Vec<Child> = Vec::new();
    let Some((Child::Element(first), after)) = children.split_first() else {
        rules.faults.push(untitled(root.line));
        // What else cannot be rebuilt is told in the same run.
        return (Top::default(), children.to_vec());
    };
    let named = |one| {
        let crumb = || pieces::crumbed(one).map(|title| (title, None));
        titled(one, is_title).or_else(crumb)
    };
    if let Some(title) = pieces::crumbed(first) {
        let says = "the pages over its title are not kept: the page begins with its title";
        rules.lose(title, says);
    }
    let (title, about, beside) = if let Some((title, about)) = named(first) {
        (title, about, Vec::new())
    } else {
        let held: Vec<&Child> = first
            .children
            .iter()
            .filter(|child| !child.is_blank())
            .collect();
        let found = match held.split_first() {
            Some((Child::Element(left), beside))
                if matches!(first.tag.as_str(), "div" | "header" | "section") =>
            {
                named(left).map(|(title, about)| (title, about, beside.to_vec()))
            }
            _ => None,
        };
        let Some((title, about, beside)) = found else {
            rules.faults.push(untitled(first.line));
            return (Top::default(), children.to_vec());
        };
        let beside: Vec<Child> = beside.into_iter().cloned().collect();
        if rules.classes(first).is_row() {
            (title, about, beside)
        } else {
            rest.extend(beside);
            (title, about, Vec::new())
        }
    };
    rest.extend(after.iter().cloned());
    // The line under the title may stand after their block.
    let next = match rest.first() {
        Some(Child::Element(next)) if about.is_none() && beside.is_empty() => Some(next),
        _ => None,
    };
    let next = next
        .filter(|next| next.tag == "p" && crate::words::is_line(&next.children))
        .cloned();
    if next.is_some() {
        rest.remove(0);
    }
    let about = about.cloned().or(next);
    for one in std::iter::once(title).chain(about.as_ref()) {
        rules.classes(one);
        rules.unmarked(one);
    }
    let is_centered = [first, title]
        .iter()
        .any(|one| Classes::of(one.class()).side() == Some("center"));
    let top = Top {
        title: title.words(),
        about: about.map(|about| about.words()),
        is_centered,
        actions: rules.children(&beside, Within::Row),
    };
    if top.title.is_empty() {
        rules.faults.push(untitled(title.line));
    }
    (top, rest)
}

/// What is said of a page that does not begin with its title.
fn untitled(line: usize) -> Fault {
    Fault::new(
        line,
        "a page begins with its title: an `h1` of words alone, alone or first in its block, with at \
         most one paragraph under it and its actions beside it",
    )
}
