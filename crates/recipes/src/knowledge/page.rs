//! What a reading prints, page by page: each passage under its address and its
//! place, and what is listed by its name alone.

use rustal_wf::Piece;

use crate::catalog;
use crate::error::Error;
use crate::explain;
use crate::knowledge::address::Address;
use crate::knowledge::address::KINDS;
use crate::knowledge::scope::Scope;
use crate::knowledge::scope::Sources;
use crate::knowledge::source;
use crate::knowledge::source::Found;
use crate::rules;

/// The longest page, in bytes, as it is printed: its frame and its last line's end
/// are of it. With what a hook puts around it, it is under what either client gives its
/// model whole.
pub(crate) const PAGE: usize = 8_000;

/// What of it is kept for its frame: 130 bytes with four numbers of one digit, so there is
/// room for numbers of eight.
const FRAME: usize = 160;

/// What of it is kept for the line that says how the next page is asked for.
const FOOT: usize = 160;

/// The most that blocks may take of a page.
const ROOM: usize = PAGE - FRAME - FOOT;

/// What of it is kept for the marks of a block and its number, of eight digits.
const NUMBERED: usize = 32;

/// The longest name that stands before each piece of a block. A longer one, of a long
/// heading, is part of the text, and the place stands for it.
const NAMED: usize = 1_000;

/// The longest purpose of a reading, in bytes: it says in a few words what is asked for.
const PURPOSE: usize = 1_000;

/// The shortest word of a purpose that names a thing.
const TELLS: usize = 4;

/// One page of a reading.
#[derive(Clone, Debug, Default)]
pub(crate) struct Page {
    /// What is on it.
    pub(crate) text: String,
    /// The passages of it that a decision may rest on.
    pub(crate) passages: Vec<rustal_wf::Passage>,
}

/// One thing that is printed.
#[derive(Debug)]
struct Block {
    /// What it is called.
    head: String,
    /// Where it stands.
    place: String,
    /// Its text.
    text: String,
    /// The passage it is; none for what no decision may rest on.
    passage: Option<rustal_wf::Passage>,
}

/// The pages of a reading of `scope`, asked for `purpose`.
///
/// # Errors
///
/// [`Error::Refused`] when what stands at an address is not known, and for a purpose
/// that is too long to be printed.
pub(crate) fn pages(
    root: &std::path::Path,
    sources: &Sources,
    scope: &Scope,
    purpose: Option<&str>,
) -> Result<Vec<Page>, Error> {
    let long = purpose.map_or(0, str::len);
    if long > PURPOSE {
        return Err(Error::Refused(format!(
            "`--for` has {long} bytes, and {PURPOSE} is the most: say in a few words what the \
             change is asked to do"
        )));
    }
    let mut blocks = Vec::new();
    for (address, _) in &scope.required {
        if *address == Address::Inventory {
            blocks.push(inventory(sources, purpose.unwrap_or_default())?);
            continue;
        }
        let behind = sources.now.behind(root, address)?;
        if behind.is_empty() {
            let versions = sources.versions(address)?;
            let both = versions.both();
            blocks.extend(
                both.into_iter()
                    .map(|(found, is_past)| block(address, found, is_past)),
            );
        } else {
            blocks.push(outrun(sources, address, &behind)?);
        }
    }
    let mut out = laid(&blocks);
    if !scope.listed.is_empty() {
        let lines: Vec<String> = scope
            .listed
            .iter()
            .map(|(address, about)| format!("by name alone: {address}: {about}\n"))
            .collect();
        let pieces = lines.iter().flat_map(|line| split(line, ROOM));
        for line in pieces {
            put(&mut out, &line);
        }
    }
    let of = out.len();
    let numbered = out.iter_mut().enumerate();
    for (nth, page) in numbered {
        let next = nth.saturating_add(2);
        if next <= of {
            page.text.push_str(&format!(
                "page {next} of {of} is printed by the same command with `--page {next}`\n"
            ));
        }
    }
    Ok(out)
}

/// The passages of `pages`, each once and whole.
pub(crate) fn passages(pages: &[Page]) -> Vec<rustal_wf::Passage> {
    let mut out: Vec<rustal_wf::Passage> = Vec::new();
    let every = pages.iter().flat_map(|page| &page.passages);
    for one in every {
        let whole = rustal_wf::Passage {
            piece: None,
            ..one.clone()
        };
        if !out.contains(&whole) {
            out.push(whole);
        }
    }
    out
}

/// What was `found` at `address`, as it is printed.
fn block(address: &Address, found: &Found, is_past: bool) -> Block {
    let passage = Some(rustal_wf::Passage {
        address: address.to_string(),
        hash: found.hash(address),
        is_past,
        piece: None,
    });
    let when = if is_past { ", as the run began" } else { "" };
    match found {
        Found::Here(one) => Block {
            head: format!("{address}{when}"),
            place: one.place.clone(),
            text: one.text.clone(),
            passage,
        },
        Found::Absent(names) => {
            let there = if names.is_empty() {
                "There is none of its kind.".to_owned()
            } else {
                format!("There are: {}.", names.join(", "))
            };
            Block {
                head: format!("absent {address}{when}"),
                place: String::new(),
                text: format!("{there} {}\n", source::maker(address)),
                passage,
            }
        }
    }
}

/// The section `address`, which is `behind` those files: it is no source, and they
/// stand beside it.
fn outrun(sources: &Sources, address: &Address, behind: &[String]) -> Result<Block, Error> {
    let mut text = String::new();
    let mut place = String::new();
    if let Found::Here(one) = sources.now.find(address)? {
        text = one.text;
        place = one.place;
    }
    for file in behind {
        text.push_str(&format!(
            "-- {file} is not as it was explained, so the section is no source; it says now:\n{}",
            sources.now.text(file)?
        ));
    }
    Ok(Block {
        head: format!("behind {address}"),
        place,
        text,
        passage: None,
    })
}

/// The names there are, by kind, and first those that share a word with `purpose`.
fn inventory(sources: &Sources, purpose: &str) -> Result<Block, Error> {
    let mut kinds: Vec<(&str, Vec<(String, String)>)> = Vec::new();
    let mut entities = Vec::new();
    for (_, entity) in sources.now.entities()? {
        let fields: Vec<&str> = entity
            .fields
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let words = format!("{} {}", rules::snake(&entity.name), fields.join(" "));
        entities.push((format!("entity:{}", entity.name), words));
    }
    kinds.push(("entities", entities));
    let capabilities = sources.now.capabilities()?.into_iter().map(|(_, one)| {
        let words = format!("{} {}", one.name, one.about());
        (format!("capability:{}", one.name), words)
    });
    kinds.push(("capabilities", capabilities.collect()));
    let ruled = sources.now.rules()?.into_iter();
    let ruled = ruled.map(|(_, one)| (format!("rule:{}", one.name), one.says));
    kinds.push(("rules", ruled.collect()));
    let sections = sources.now.sections()?.into_iter();
    let sections = sections.map(|one| (one.place(), one.title));
    kinds.push(("pages of docs", sections.collect()));
    for kind in &KINDS {
        let things = sources.now.things(kind)?.into_iter().map(|(name, _)| {
            let words = rules::snake(&name);
            (format!("{}:{name}", kind.name), words)
        });
        kinds.push((kind.name, things.collect()));
    }
    let recipes = catalog::recipes()?.into_iter().filter_map(|one| {
        let name = one.command.split(' ').nth(1)?.to_owned();
        let words = format!("{name} {}", one.capability);
        Some((format!("recipe:{name}"), words))
    });
    kinds.push(("recipes", recipes.collect()));

    let asked: Vec<&str> = purpose
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= TELLS)
        .collect();
    let mut text = String::new();
    let sharing: Vec<&str> = kinds
        .iter()
        .flat_map(|(_, all)| all)
        .filter(|(_, words)| asked.iter().any(|word| source::shares(words, word)))
        .map(|(address, _)| address.as_str())
        .collect();
    if !sharing.is_empty() {
        text.push_str(&format!("sharing a word: {}\n", sharing.join(", ")));
    }
    for (kind, all) in &kinds {
        if !all.is_empty() {
            let names: Vec<&str> = all.iter().map(|(address, _)| address.as_str()).collect();
            text.push_str(&format!("{kind}: {}\n", names.join(", ")));
        }
    }
    Ok(Block {
        head: format!("inventory for \"{purpose}\""),
        place: String::new(),
        text,
        passage: None,
    })
}

/// `blocks` on pages, each block whole where it fits on one.
fn laid(blocks: &[Block]) -> Vec<Page> {
    let mut out = vec![Page::default()];
    for block in blocks {
        let is_long = block.head.len() > NAMED;
        let (head, text) = if is_long {
            let text = format!("[{}]\n{}", block.head, block.text);
            (block.place.as_str(), text)
        } else {
            (block.head.as_str(), block.text.clone())
        };
        let place = if is_long { "" } else { block.place.as_str() };
        let marks = NUMBERED
            .saturating_add(head.len())
            .saturating_add(place.len());
        let pieces = split(&text, ROOM.saturating_sub(marks));
        let of = pieces.len();
        let numbered = pieces.into_iter().enumerate();
        for (at, text) in numbered {
            let nth = at.saturating_add(1);
            let number = if of > 1 {
                format!(" ({nth} of {of})")
            } else {
                String::new()
            };
            let end = if text.ends_with('\n') { "" } else { "\n" };
            put(
                &mut out,
                &format!("[{head}{number}] {place}\n{text}{end}\n"),
            );
            if let (Some(page), Some(passage)) = (out.last_mut(), &block.passage) {
                page.passages.push(rustal_wf::Passage {
                    piece: (of > 1).then_some(Piece { nth, of }),
                    ..passage.clone()
                });
            }
        }
    }
    out
}

/// Puts `text` on the last of `pages`, or on a new one when it is full.
fn put(pages: &mut Vec<Page>, text: &str) {
    let used = pages.last().map_or(0, |page| page.text.len());
    if used > 0 && used.saturating_add(text.len()) > ROOM {
        pages.push(Page::default());
    }
    if let Some(page) = pages.last_mut() {
        page.text.push_str(text);
    }
}

/// `text` in pieces of at most `room` bytes, parted at the end of a line where one
/// is short enough.
fn split(text: &str, room: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for line in text.split_inclusive('\n') {
        for letter in parts(line, room) {
            let used = out.last().map_or(0, String::len);
            if used > 0 && used.saturating_add(letter.len()) > room {
                out.push(String::new());
            }
            if let Some(last) = out.last_mut() {
                last.push_str(letter);
            }
        }
    }
    out
}

/// `line` whole when it is at most `room` bytes, and else its letters.
fn parts(line: &str, room: usize) -> Vec<&str> {
    if line.len() <= room {
        vec![line]
    } else {
        line.split_inclusive(|_: char| true).collect()
    }
}

/// How a page is printed: between two lines that name its reading, the last with the
/// `token` that says it was read to its end.
pub(crate) fn framed(text: &str, nth: usize, of: usize, reading: &str, token: &str) -> String {
    format!(
        "<<< page {nth} of {of}, reading {reading}\n{text}\n>>> end of page {nth} of {of}, reading \
         {reading}, token {token}."
    )
}

/// How many `things` there are, in words.
pub(crate) fn counted(count: usize, thing: &str) -> String {
    explain::counted(count, thing)
}
