//! What a layout marks: the regions its markup has, and the blocks a page fills
//! them by.

use crate::component;
use crate::template;
use crate::template::Shape;

/// What marks a region of a layout's markup.
const MARK: &str = "data-region=\"";

/// What begins a region that a layout sends to Tessera, up to its name.
const SENT: &str = "<template data-target=\"";

/// The region every layout has, which is the page's own.
pub const MAIN: &str = "main";

/// The regions the layout `source` marks, [`MAIN`] first and the others as they
/// stand.
#[must_use]
pub fn regions(source: &str) -> Vec<String> {
    let mut out: Vec<String> = named(source, MARK).map(str::to_owned).collect();
    // Stable: the others keep their order.
    out.sort_by_key(|name| name != MAIN);
    out
}

/// What is wrong with the regions of the layout `source`, one line each: a page
/// fills what it declares, and Tessera replaces what it marks.
#[must_use]
pub fn mistakes(source: &str) -> Vec<String> {
    let declared = match component::declaration(source) {
        Ok(declared) => declared.unwrap_or_default(),
        Err((line, why)) => return vec![format!("line {line}: {why}")],
    };
    let blocks: Vec<String> = template::pieces(source)
        .iter()
        .filter(|piece| piece.shape == Shape::Tag && template::word(&piece.text) == "block")
        .filter_map(|piece| piece.text.split_whitespace().find(|word| is_name(word)))
        .map(str::to_owned)
        .collect();
    let mut out = Vec::new();
    if declared.region(MAIN).is_none() {
        out.push(format!(
            "it declares no `@region {MAIN}`, which every page fills"
        ));
    }
    for region in &declared.regions {
        let count = blocks.iter().filter(|block| **block == region.name).count();
        if count != 1 {
            out.push(format!(
                "it declares the region `{0}`, and has `{{% block {0} %}}` {count} times; a page \
                 fills it by one",
                region.name
            ));
        }
    }
    let marked = regions(source);
    if !marked.iter().any(|name| name == MAIN) {
        out.push(format!("no element of it is `{MARK}{MAIN}\"`"));
    }
    for (nth, name) in marked.iter().enumerate() {
        if marked.iter().take(nth).any(|earlier| earlier == name) {
            out.push(format!("it marks the region `{name}` twice"));
        } else if !source.contains(&format!("data-target=\"{name}\">{{{{")) {
            out.push(format!(
                "it marks the region `{name}`, and its block `regions` sends no \
                 `<template data-target=\"{name}\">`, so a visit never replaces it"
            ));
        }
    }
    for name in named(source, SENT) {
        if !marked.iter().any(|mark| mark == name) {
            out.push(format!(
                "its block `regions` sends the region `{name}`, and no element of it is \
                 `{MARK}{name}\"`, so it replaces nothing"
            ));
        }
    }
    out
}

/// The name after each `start` in `source`, which a quote ends.
fn named<'source>(source: &'source str, start: &'source str) -> impl Iterator<Item = &'source str> {
    source
        .split(start)
        .skip(1)
        .filter_map(|rest| rest.split_once('"'))
        .map(|(name, _)| name)
}

/// Whether `word` of a block's tag is the block's name.
fn is_name(word: &str) -> bool {
    word != "block" && word.starts_with(|c: char| c.is_alphabetic())
}
