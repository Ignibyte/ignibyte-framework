//! Which files a page may explain, and which of those a run changed are the
//! recipes' own. A generated file is what its recipe writes of a spec, so the
//! spec is what a page explains. The recipes' plan proves it, byte for byte: a
//! first line that says `@generated` is anyone's to write.

use std::path::Path;

use rustal_wf::Area;

use crate::catalog::Kind;
use crate::engine;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;

/// The app's folders that hold proofs, assets and what the app keeps.
const LEFT: [&str; 4] = ["public/", "resources/css/", "storage/", "tests/"];

/// The files that are lists of what others hold.
const LISTS: [&str; 3] = ["Cargo.lock", "package-lock.json", "surface.jsonl"];

/// Whether a page may explain the app's file `path`. All that is not left out
/// by name is in, so a kind of file no one thought of asks for a page.
pub(crate) fn is_source(path: &str) -> bool {
    let hidden = path.split('/').any(|part| part.starts_with('.'));
    let left = LEFT.iter().any(|folder| path.starts_with(folder)) || LISTS.contains(&path);
    match Area::of(path) {
        Area::App => !hidden && !left,
        Area::Model => !hidden && path.starts_with("product/"),
        Area::Record | Area::Prose | Area::Draft | Area::Promise | Area::Ruler => false,
    }
}

/// What the recipes write into an app as it stands.
#[derive(Debug)]
pub(crate) struct Recipes {
    /// Their plan.
    plan: Vec<Planned>,
}

impl Recipes {
    /// The recipes' plan for the app at `root`.
    ///
    /// # Errors
    ///
    /// What [`entity::planned`] returns: a spec that is refused, say.
    pub(crate) fn new(root: &Path) -> Result<Self, Error> {
        Ok(Self {
            plan: entity::planned(root)?,
        })
    }

    /// The recipe that writes the whole of `path` as `text` has it; none when
    /// no recipe does.
    pub(crate) fn writes(&self, path: &str, text: &str) -> Option<&str> {
        self.plan
            .iter()
            .find(|one| one.path == path && one.kind == Kind::Generated && one.text == text)
            .map(|one| one.recipe.as_str())
    }

    /// Whether all that differs between `was`, the file `path` before, and
    /// `now` is the recipes': the whole file, or its regions and its wires.
    pub(crate) fn made(&self, path: &str, was: Option<&str>, now: &str) -> bool {
        if self.writes(path, now).is_some() {
            return true;
        }
        let parts: Vec<&Planned> = self
            .plan
            .iter()
            .filter(|one| one.path == path && matches!(one.kind, Kind::Region | Kind::Wire))
            .collect();
        // A region changed by hand is not what its recipe writes.
        let current = parts
            .iter()
            .filter(|one| one.kind == Kind::Region)
            .all(|one| engine::region(one, now).is_ok_and(|text| text == now));
        !parts.is_empty() && current && rest(&parts, was.unwrap_or_default()) == rest(&parts, now)
    }
}

/// The lines of `text` that are of none of `parts`, blank ones aside: a recipe
/// puts a blank line before a region.
fn rest<'text>(parts: &[&Planned], text: &'text str) -> Vec<&'text str> {
    let regions: Vec<(String, String)> = parts.iter().filter_map(|one| one.markers()).collect();
    let mut out = Vec::new();
    // The line that ends the region being passed over.
    let mut last: Option<&str> = None;
    for line in text.lines() {
        if let Some(end) = last {
            if line.trim() == end {
                last = None;
            }
            continue;
        }
        last = regions
            .iter()
            .find(|(begin, _)| line.trim() == begin)
            .map(|(_, end)| end.as_str());
        let is_wire = parts
            .iter()
            .any(|one| one.kind == Kind::Wire && one.text.trim() == line.trim());
        if last.is_none() && !is_wire && !line.trim().is_empty() {
            out.push(line);
        }
    }
    out
}
