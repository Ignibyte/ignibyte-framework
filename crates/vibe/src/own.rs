//! A component of the app's own in a draft: an element with `data-component`,
//! which keeps its markup as it is written.

use std::ops::Range;

use crate::draft::Element;
use crate::fault::Fault;

/// The attribute that names one.
pub(crate) const NAME: &str = "data-component";

/// The attribute that names a prop of it: what the element says.
const PROP: &str = "data-prop";

/// The elements a component leaves to the library, whose own have what a form,
/// a keyboard and a screen reader need.
const LIBRARY: [&str; 6] = ["button", "form", "h1", "input", "select", "textarea"];

/// What begins a tag of a template.
const TAGS: [&str; 3] = ["{{", "{%", "{#"];

/// A component of the app's own, as its draft has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// Its name, in Pascal case.
    pub name: String,
    /// What the comment right above it says it is for, when there is one.
    pub about: Option<String>,
    /// The names of its props, each a text.
    pub props: Vec<String>,
    /// Its markup, as a template has it.
    pub markup: String,
    /// Whether its markup draws an icon of the library's.
    pub has_icon: bool,
    /// The line of the draft it is on first.
    pub line: usize,
}

/// What a component is given where it stands: each prop with its text.
pub(crate) type Says = Vec<(String, String)>;

/// The component `element` of the draft `text` is, and what it is given there.
///
/// # Errors
///
/// A [`Fault`] for each thing in it that no page may have.
pub(crate) fn read(
    text: &str,
    dropped: &[Range<usize>],
    element: &Element,
) -> Result<(Own, Says), Vec<Fault>> {
    let name = element.value(NAME).unwrap_or_default();
    let mut faults = Vec::new();
    let mut fault = |at: &Element, says: String| faults.push(Fault::new(at.line, says));
    let is_pascal = name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric());
    if !is_pascal {
        fault(
            element,
            format!("`{name}` is not a component's name: Pascal case, as `WeekBars`"),
        );
    }
    let mut given: Says = Vec::new();
    let mut cuts: Vec<(Range<usize>, String)> = Vec::new();
    let mut has_icon = false;
    for one in element.all() {
        for attribute in &one.attributes {
            let name = attribute.name.as_str();
            if name == NAME && one.line != element.line && one.value(NAME).is_some() {
                fault(
                    one,
                    format!("`{NAME}` within another; give it to one of the two"),
                );
            } else if name == "style" || name.starts_with("on") {
                fault(
                    one,
                    format!("`{name}`: the app's policy lets no element have one; take it out"),
                );
            } else if [NAME, PROP].contains(&name) {
                cuts.push((attribute.place.clone(), String::new()));
            }
        }
        if LIBRARY.contains(&one.tag.as_str()) {
            fault(
                one,
                format!(
                    "`{name}` makes its own `{}`, which the library has",
                    one.tag
                ),
            );
        }
        if let Some(prop) = one.value(PROP) {
            let is_name = prop.starts_with(|c: char| c.is_ascii_lowercase())
                && prop
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if !is_name || given.iter().any(|(held, _)| held == prop) {
                fault(
                    one,
                    format!("`{prop}` is not a prop's name, in snake case and given once"),
                );
            }
            if one.elements().next().is_some() {
                fault(
                    one,
                    format!("the element of the prop `{prop}` holds words alone"),
                );
            }
            cuts.push((one.inner.clone(), format!("{{{{ {prop} }}}}")));
            given.push((prop.to_owned(), one.words()));
        }
        if let Some(icon) = one.icon().filter(|_| one.tag != "svg") {
            if let Some(says) = ignibyte_views::icons::refused(icon) {
                fault(one, says);
            }
            let size = crate::classes::Classes::of(one.class()).icon();
            cuts.push((
                one.place.clone(),
                format!("{{{{ icon(\"{icon}\", size=\"{size}\") }}}}"),
            ));
            has_icon = true;
        }
    }
    // A script or a style in it was told of as it was read.
    let within = dropped
        .iter()
        .filter(|place| element.place.contains(&place.start));
    cuts.extend(within.map(|place| (place.clone(), String::new())));
    let source = text.get(element.place.clone()).unwrap_or_default();
    if let Some(tag) = TAGS.iter().find(|tag| source.contains(*tag)) {
        fault(
            element,
            format!("`{tag}` begins a template's own tag; write it another way"),
        );
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let own = Own {
        name: name.to_owned(),
        about: element.comment.clone().filter(|about| !about.is_empty()),
        props: given.iter().map(|(name, _)| name.clone()).collect(),
        markup: indented(&cut(text, &element.place, cuts)),
        has_icon,
        line: element.line,
    };
    Ok((own, given))
}

/// The part `place` of `text`, with each of `cuts` replaced. One cut within
/// another is left out.
pub(crate) fn cut(
    text: &str,
    place: &Range<usize>,
    mut cuts: Vec<(Range<usize>, String)>,
) -> String {
    cuts.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::new();
    let mut at = place.start;
    for (range, instead) in cuts {
        if range.start < at || range.end > place.end {
            continue;
        }
        out.push_str(text.get(at..range.start).unwrap_or_default());
        out.push_str(&instead);
        at = range.end;
    }
    out.push_str(text.get(at..place.end).unwrap_or_default());
    out
}

/// `markup`, whose first line begins where it does, with the rest moved left
/// as far as its last line.
fn indented(markup: &str) -> String {
    let depth = markup
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or_default();
    let lines: Vec<&str> = markup
        .lines()
        .enumerate()
        .map(|(nth, line)| match nth {
            0 => line,
            _ => line.get(depth..).unwrap_or_default(),
        })
        .map(str::trim_end)
        .collect();
    lines.join("\n")
}
