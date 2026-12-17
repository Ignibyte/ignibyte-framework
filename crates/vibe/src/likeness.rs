//! Whether a page is like the draft it was made from. The two are drawn in
//! one browser and measured by it; [`unlike`] holds the one to the other.
//!
//! A page is alike when it has the draft's words and parts, in the draft's
//! order, each in its place to within [`PLACE`], and a picture with something
//! where the draft's has something, all but [`INK`] of it. It is not the same
//! pixels: the library draws the page, so its type, its colors and its spaces
//! are the app's.

use serde::Deserialize;

/// How far a line or a part may stand from its place, as a share of the
/// content's width or height: about 60 pixels of 960.
pub const PLACE: f64 = 0.06;

/// How much wider or narrower a field, a table or a picture may be, as a
/// share of the content's width.
pub const WIDTH: f64 = 0.15;

/// How much of what is drawn in either picture may have nothing beside it in
/// the other.
pub const INK: f64 = 0.10;

/// The least height, as a share of its width, that content is measured
/// against, so that a pixel of a short page is not a large share of it.
const SHORT: f64 = 0.5;

/// The most words told of where two texts part.
const TOLD: usize = 8;

/// What a cell of a picture is when something is drawn in it.
const DRAWN: char = '#';

/// Where something stands, in pixels from the content's own corner.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Place {
    /// Its left edge.
    pub left: f64,
    /// Its upper edge.
    pub top: f64,
    /// Its right edge.
    pub right: f64,
    /// Its lower edge.
    pub bottom: f64,
}

/// A word.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Word {
    /// The word.
    pub text: String,
    /// The line it is of: those of one block of text have one number.
    pub line: u32,
    /// Where it stands.
    pub at: Place,
}

/// A thing a page is made of that is more than words.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Piece {
    /// What it is: `heading`, `link`, `button`, `field`, `table` or
    /// `picture`.
    pub kind: String,
    /// What it says, or of a field its type and what is in it.
    pub name: String,
    /// Where it stands.
    pub at: Place,
}

/// A draft or a page, as the browser drew it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Drawing {
    /// Why it could not be drawn, when it could not.
    pub failed: Option<String>,
    /// How wide its content is, in pixels.
    pub width: f64,
    /// How high its content is, in pixels.
    pub height: f64,
    /// Its words, in order.
    pub words: Vec<Word>,
    /// Its parts, in order.
    pub parts: Vec<Piece>,
    /// Its picture, as rows of cells: `#` where something is drawn, and `.`
    /// where nothing is.
    pub ink: Vec<String>,
}

impl Place {
    /// The least place that holds both.
    fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

impl Drawing {
    /// `place` as shares of this drawing's content.
    fn share(&self, place: Place) -> Place {
        let width = self.width.max(1.0);
        let height = self.height.max(width * SHORT);
        Place {
            left: place.left / width,
            top: place.top / height,
            right: place.right / width,
            bottom: place.bottom / height,
        }
    }
}

/// How `page` is not like `draft`, a line for each way; none when it is.
#[must_use]
pub fn unlike(draft: &Drawing, page: &Drawing) -> Vec<String> {
    let mut out = Vec::new();
    for (side, drawing) in [("draft", draft), ("page", page)] {
        if let Some(reason) = &drawing.failed {
            out.push(format!("the {side} cannot be drawn: {reason}"));
        }
    }
    if !out.is_empty() {
        return out;
    }
    let words = |drawing: &Drawing| -> Vec<String> {
        drawing.words.iter().map(|word| word.text.clone()).collect()
    };
    match parting(&words(draft), &words(page)) {
        Some((had, has)) => out.push(format!(
            "the words part: the draft says {}, and the page {}",
            told(&had, " "),
            told(&has, " ")
        )),
        None => out.extend(moved_lines(draft, page)),
    }
    let names = |drawing: &Drawing| -> Vec<String> { drawing.parts.iter().map(named).collect() };
    match parting(&names(draft), &names(page)) {
        Some((had, has)) => out.push(format!(
            "the parts differ: the draft has {}, and the page {}",
            told(&had, ", "),
            told(&has, ", ")
        )),
        None => out.extend(moved_parts(draft, page)),
    }
    out.extend(redrawn(&draft.ink, &page.ink));
    out
}

/// A part as it is told: its kind, and what it says.
fn named(part: &Piece) -> String {
    if part.name.is_empty() {
        format!("a {}", part.kind)
    } else {
        format!("the {} “{}”", part.kind, part.name)
    }
}

/// What of `had` and of `has` is left once what they begin and end with alike
/// is taken away; none when they are the same.
fn parting(had: &[String], has: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    if had == has {
        return None;
    }
    let alike = |pairs: &mut dyn Iterator<Item = (&String, &String)>| {
        pairs.take_while(|(one, other)| one == other).count()
    };
    let before = alike(&mut had.iter().zip(has));
    let most = had.len().min(has.len()) - before;
    let after = alike(&mut had.iter().rev().zip(has.iter().rev()).take(most));
    let middle = |all: &[String]| -> Vec<String> {
        all.iter()
            .take(all.len() - after)
            .skip(before)
            .cloned()
            .collect()
    };
    Some((middle(had), middle(has)))
}

/// `all` on one line, the first [`TOLD`] of them.
fn told(all: &[String], between: &str) -> String {
    let more = if all.len() > TOLD { " …" } else { "" };
    let first: Vec<&str> = all.iter().take(TOLD).map(String::as_str).collect();
    if first.is_empty() {
        "nothing there".to_owned()
    } else {
        format!("`{}{more}`", first.join(between))
    }
}

/// A fault for each line of the draft that stands elsewhere in the page,
/// which has the same words.
fn moved_lines(draft: &Drawing, page: &Drawing) -> Vec<String> {
    let mut lines: Vec<(u32, Vec<String>, Place, Place)> = Vec::new();
    for (had, has) in draft.words.iter().zip(&page.words) {
        match lines.last_mut() {
            Some((line, text, was, is)) if *line == had.line => {
                text.push(had.text.clone());
                *was = was.with(had.at);
                *is = is.with(has.at);
            }
            _ => lines.push((had.line, vec![had.text.clone()], had.at, has.at)),
        }
    }
    lines
        .iter()
        .filter_map(|(_, text, was, is)| {
            moved(&told(text, " "), draft.share(*was), page.share(*is))
        })
        .collect()
}

/// A fault for each part of the draft that stands elsewhere in the page,
/// which has the same parts, and for each that is of another width.
fn moved_parts(draft: &Drawing, page: &Drawing) -> Vec<String> {
    draft
        .parts
        .iter()
        .zip(&page.parts)
        // What has words was judged by them.
        .filter(|(had, _)| matches!(had.kind.as_str(), "field" | "table" | "picture"))
        .filter_map(|(had, has)| {
            let (was, is) = (draft.share(had.at), page.share(has.at));
            let (wide, now) = (was.right - was.left, is.right - is.left);
            moved(&named(had), was, is).or_else(|| {
                ((wide - now).abs() > WIDTH).then(|| {
                    format!(
                        "{} is {} of the content's width, and {} in the draft",
                        named(had),
                        percent(now),
                        percent(wide)
                    )
                })
            })
        })
        .collect()
}

/// The fault of `what`, which stood at `was` and stands at `is`, when that is
/// another place. One edge in its place is enough: type of another size moves
/// the others.
fn moved(what: &str, was: Place, is: Place) -> Option<String> {
    let across = nearest(&[
        is.left - was.left,
        f64::midpoint(is.left, is.right) - f64::midpoint(was.left, was.right),
        is.right - was.right,
    ]);
    let down = f64::midpoint(is.top, is.bottom) - f64::midpoint(was.top, was.bottom);
    let mut told = Vec::new();
    for (far, less, more) in [
        (across, "to the left", "to the right"),
        (down, "higher", "lower"),
    ] {
        if far.abs() > PLACE {
            let way = if far < 0.0 { less } else { more };
            told.push(format!("{} {way}", percent(far.abs())));
        }
    }
    (!told.is_empty()).then(|| {
        format!(
            "{what} stands elsewhere than in the draft: {}",
            told.join(" and ")
        )
    })
}

/// The one of `all` nearest to nothing.
fn nearest(all: &[f64]) -> f64 {
    all.iter().copied().fold(f64::INFINITY, |least, one| {
        if one.abs() < least.abs() { one } else { least }
    })
}

/// The fault of two pictures that are drawn in other places, when more than
/// [`INK`] of either has nothing near it in the other.
fn redrawn(had: &[String], has: &[String]) -> Option<String> {
    let (gone, of) = alone(had, has);
    let (new, among) = alone(has, had);
    let share = f64::from(gone + new) / f64::from(of + among).max(1.0);
    (share > INK).then(|| {
        format!(
            "the pictures differ in {} of what is drawn, and {} is the most",
            percent(share),
            percent(INK)
        )
    })
}

/// How many drawn cells of `one` have none drawn at or beside them in
/// `other`, and how many are drawn.
fn alone(one: &[String], other: &[String]) -> (u32, u32) {
    let (mut without, mut drawn) = (0, 0);
    for (row, cells) in one.iter().enumerate() {
        let near: Vec<&String> = other
            .iter()
            .skip(row.saturating_sub(1))
            .take(row.min(1) + 2)
            .collect();
        for (column, _) in cells.chars().enumerate().filter(|(_, cell)| *cell == DRAWN) {
            drawn += 1;
            let beside = near.iter().any(|cells| {
                cells
                    .chars()
                    .skip(column.saturating_sub(1))
                    .take(column.min(1) + 2)
                    .any(|cell| cell == DRAWN)
            });
            if !beside {
                without += 1;
            }
        }
    }
    (without, drawn)
}

/// A share as a reader is told it.
fn percent(share: f64) -> String {
    format!("{:.0} %", share * 100.0)
}
