//! Holds the pages of an app to its files: which sections are owed new words,
//! and which files are owed a section. It is asked of the files on disk, of
//! what is staged and of a commit alike, for each is a tree of git's.

use std::collections::BTreeMap;

use rustal_wf::Event;
use rustal_wf::Held;
use rustal_wf::Moment;
use rustal_wf::Said;
use rustal_wf::beside;
use rustal_wf::since;

use crate::explain::cover;
use crate::explain::page::Page;
use crate::explain::page::Section;
use crate::explain::seen::Seen;

/// How many words a statement has that shows where a section went.
const TELLING: usize = 4;

/// How much of a hash a line shows.
const SHORT: usize = 12;

/// An app as a tree has it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sight {
    /// Its pages.
    pub(crate) pages: Vec<Page>,
    /// The files a page may explain, each with the hash of what it holds.
    pub(crate) files: BTreeMap<String, String>,
}

impl Sight {
    /// Every section with a marker.
    pub(crate) fn sections(&self) -> impl Iterator<Item = &Section> {
        self.pages.iter().flat_map(|page| &page.sections)
    }

    /// Whether a section names `path`.
    pub(crate) fn explains(&self, path: &str) -> bool {
        self.sections().any(|section| section.names(path))
    }

    /// The hash of what `path` holds; none when it is not there.
    fn hash(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    /// The files that are not as `base` has them, those that are gone aside.
    pub(crate) fn changed(&self, base: &Self) -> Vec<String> {
        self.files
            .iter()
            .filter(|(path, hash)| base.files.get(*path) != Some(hash))
            .map(|(path, _)| path.clone())
            .collect()
    }
}

/// What is owed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owed {
    /// The file it is owed for; none for a fault of a page.
    pub(crate) path: Option<String>,
    /// What the file holds now; none when it is gone.
    now: Option<String>,
    /// Where: the page, its line and the section's heading; a page alone for a
    /// fault of it, and nothing for a file no section names.
    pub(crate) place: String,
    /// The page to mend, for the command that records it.
    pub(crate) page: Option<String>,
    /// Why.
    why: Why,
}

/// Why something is owed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Why {
    /// The section says nothing it did not say of these bytes.
    Old(Option<String>),
    /// Its words are right, and the hash beside the file is not there yet, or
    /// is another's.
    Unrecorded,
    /// It names a file that is not there.
    Gone,
    /// It named the file at the base, and is not there, or names it no more.
    Lost,
    /// No section names the file.
    Bare,
    /// The page cannot be read as it is written.
    Fault(String),
}

impl Owed {
    /// The fault `fault` of the line `line` of `page`.
    pub(crate) fn fault(page: &str, line: usize, fault: String) -> Self {
        Self {
            path: None,
            now: None,
            place: format!("{page}:{line}"),
            page: Some(page.to_owned()),
            why: Why::Fault(fault),
        }
    }

    /// What it is known by once it is told: a change of the same file to other
    /// bytes is another, and so is another section.
    pub(crate) fn key(&self) -> String {
        let now = self.now.as_deref().unwrap_or("none");
        // A line that moved is the same fault.
        let place = self.place.split_once(' ').map_or("", |(_, title)| title);
        let page = self.page.as_deref().unwrap_or_default();
        let path = self.path.as_deref().unwrap_or_default();
        let fault = match &self.why {
            Why::Fault(fault) => fault.as_str(),
            Why::Old(_) | Why::Unrecorded | Why::Gone | Why::Lost | Why::Bare => "",
        };
        format!("{path} {now} {page} {place} {fault}")
    }

    /// Whether new words are owed, and not a hash alone.
    pub(crate) fn asks_for_words(&self) -> bool {
        self.why != Why::Unrecorded
    }

    /// What a run's record keeps of it: where, and for which file. A heading and a
    /// marker are what an agent wrote, and may never ship.
    pub(crate) fn kept(&self) -> String {
        let place = self.place.split(' ').next().unwrap_or_default();
        let path = self.path.as_deref().unwrap_or_default();
        match &self.why {
            Why::Old(_) => format!("due  {place}: new words for {path}"),
            Why::Unrecorded => format!("due  {place}: the hash of {path}"),
            Why::Gone => format!("due  {place}: a file it names is not there"),
            Why::Lost => format!("lost {place} explained {path}"),
            Why::Bare => format!("bare {path} is in no section"),
            Why::Fault(_) => format!("bad  {place}: its marker"),
        }
    }

    /// The lines that say it: what is wrong, then how it is mended.
    pub(crate) fn lines(&self) -> [String; 2] {
        let path = self.path.as_deref().unwrap_or_default();
        let place = &self.place;
        let page = self.page.as_deref().unwrap_or_default();
        let now = short(self.now.as_deref());
        match &self.why {
            Why::Old(seen) => [
                format!(
                    "due  {place}: {path} is {now}, and its words are of {}",
                    short(seen.as_deref())
                ),
                format!(
                    "     say in the section what is so now, in words it did not have, then \
                     `ignibyte wiki record {page}`"
                ),
            ],
            Why::Unrecorded => [
                format!("due  {place}: the hash of {path} ({now}) is not beside it"),
                format!("     `ignibyte wiki record {page}` writes it"),
            ],
            Why::Gone => [
                format!("due  {place}: {path} is not a file of the app's"),
                "     name what took its place, or take the line out, and say in the section what \
                 is so now"
                    .to_owned(),
            ],
            Why::Lost => [
                format!("lost {place} explained {path}, and is not there or names it no more"),
                format!(
                    "     put it back and mend it, or name {path} in the section that took its \
                     place, under the line `was {}`",
                    unlined(place)
                ),
            ],
            Why::Bare => [
                format!("bare {path} is changed, and no section of `docs/` explains it"),
                format!(
                    "     say what it does in a page, with `<!-- explains`, `{path}` and `-->` \
                     on lines of their own right under the section's heading, then `ignibyte \
                     wiki record <page>`"
                ),
            ],
            Why::Fault(fault) => [
                format!("bad  {place}: {fault}"),
                "     mend the marker; `ignibyte wiki check` reads it again".to_owned(),
            ],
        }
    }
}

/// `place` less its line: `docs/holds.md "Holds"`.
fn unlined(place: &str) -> String {
    match place.split_once(' ') {
        Some((page, title)) => format!(
            "{} {title}",
            page.rsplit_once(':').map_or(page, |(page, _)| page)
        ),
        None => place.to_owned(),
    }
}

/// `hash` as a line shows it.
fn short(hash: Option<&str>) -> String {
    match hash {
        Some(hash) => format!("git:{}", hash.get(..SHORT).unwrap_or(hash)),
        None => "gone".to_owned(),
    }
}

/// A moment of a run's record: what its pages said for the first time, and the
/// files that had changed.
pub(crate) type Told<'log> = (&'log [Said], &'log [Held]);

/// The app as a run began from it, as the run's record tells it since, and as
/// it is.
#[derive(Debug)]
pub(crate) struct Case<'case> {
    /// What it began from.
    pub(crate) base: &'case Sight,
    /// Each moment its pages said something new, the oldest first.
    pub(crate) moments: &'case [Told<'case>],
    /// What it is now.
    pub(crate) now: &'case Sight,
}

/// The moments of a record's `events`, since its run last began.
pub(crate) fn moments(events: &[(String, Event)]) -> Vec<Told<'_>> {
    let from = events
        .iter()
        .rposition(|(_, event)| matches!(event, Event::Begun { .. }))
        .unwrap_or_default();
    events
        .iter()
        .skip(from)
        .filter_map(|(_, event)| match event {
            Event::Explained { says, files } => Some((says.as_slice(), files.as_slice())),
            _ => None,
        })
        .collect()
}

impl Case<'_> {
    /// Everything the sections owe, the pages in order, then what was lost.
    pub(crate) fn owed(&self) -> Vec<Owed> {
        let mut out = Vec::new();
        for page in &self.now.pages {
            for (line, fault) in &page.faults {
                out.push(Owed::fault(&page.path, *line, fault.clone()));
            }
            for section in &page.sections {
                self.section(section, &mut out);
            }
        }
        for section in self.base.sections() {
            self.lost(section, &mut out);
        }
        out
    }

    /// What each of `paths`, the files that must be explained, is owed.
    pub(crate) fn bare(&self, paths: &[String]) -> Vec<Owed> {
        paths
            .iter()
            .filter(|path| self.now.hash(path).is_some() && !self.now.explains(path))
            // One the base explained is told as lost.
            .filter(|path| !self.base.explains(path))
            .map(|path| Owed {
                path: Some(path.clone()),
                now: self.now.hash(path).map(str::to_owned),
                place: String::new(),
                page: None,
                why: Why::Bare,
            })
            .collect()
    }

    /// The sections given something new to say since the base, each with the
    /// files it explains.
    pub(crate) fn rewritten(&self) -> Vec<String> {
        self.now
            .sections()
            .filter(|section| {
                let said = self.said(section);
                since(&seen::<()>(&said)).is_some_and(|at| at > 0)
            })
            .map(|section| {
                let paths: Vec<&str> = section
                    .sources
                    .iter()
                    .map(|source| source.path.as_str())
                    .collect();
                format!("{}:{} ({})", section.page, section.line, paths.join(", "))
            })
            .collect()
    }

    /// Adds what `section` owes to `out`.
    fn section(&self, section: &Section, out: &mut Vec<Owed>) {
        let said = self.said(section);
        let owed = |path: &str, why: Why| Owed {
            path: Some(path.to_owned()),
            now: self.now.hash(path).map(str::to_owned),
            place: section.place(),
            page: Some(section.page.clone()),
            why,
        };
        for source in &section.sources {
            let path = source.path.as_str();
            if !cover::is_source(path) {
                let fault = format!(
                    "{path} is no file a page explains: a test, a record, a page, an asset, a \
                     setting or a list of what others hold"
                );
                out.push(Owed::fault(&section.page, source.line, fault));
                continue;
            }
            let Some(now) = self.now.hash(path) else {
                out.push(owed(path, Why::Gone));
                continue;
            };
            let bound = self.bound(section, path, &said);
            if bound != Some(now) {
                out.push(owed(path, Why::Old(bound.map(str::to_owned))));
            } else if source.hash.as_deref() != Some(now) {
                out.push(owed(path, Why::Unrecorded));
            }
        }
        // A file that went took a part of what the section told with it.
        let gone: Vec<&str> = self
            .base
            .sections()
            .filter(|was| self.follows(section, was))
            .flat_map(|was| &was.sources)
            .map(|source| source.path.as_str())
            .filter(|path| self.now.hash(path).is_none() && !section.names(path))
            .collect();
        for path in gone {
            let bound = self.bound(section, path, &said);
            if bound.is_some() {
                out.push(owed(path, Why::Old(bound.map(str::to_owned))));
            }
        }
    }

    /// Adds each file `was`, a section of the base, explained and that nothing
    /// explains in its place.
    fn lost(&self, was: &Section, out: &mut Vec<Owed>) {
        for source in &was.sources {
            let path = source.path.as_str();
            let Some(now) = self.now.hash(path) else {
                continue;
            };
            let is_changed = self.base_hash(was, path) != Some(now);
            let mut next = self
                .now
                .sections()
                .filter(|section| self.follows(section, was) || shares(section, was));
            let is_kept = if is_changed {
                next.any(|section| section.names(path))
            } else {
                self.now.explains(path)
            };
            if !is_kept {
                out.push(Owed {
                    path: Some(path.to_owned()),
                    now: Some(now.to_owned()),
                    place: was.place(),
                    page: Some(was.page.clone()),
                    why: Why::Lost,
                });
            }
        }
    }

    /// Whether `section` stands where `was`, a section of the base, did: under
    /// its heading, on its page or on another when that page is gone; or says
    /// that it took its place.
    fn follows(&self, section: &Section, was: &Section) -> bool {
        let is_moved = !self.now.pages.iter().any(|page| page.path == was.page);
        section.is(&was.page, &was.title)
            || (is_moved && section.is(&section.page, &was.title))
            || section.was.iter().any(|(page, title)| was.is(page, title))
    }

    /// For each moment, the base, the record's and now, whether the pages had said
    /// each statement of `section` by then.
    fn said(&self, section: &Section) -> Vec<Vec<bool>> {
        let mut seen = self.base_says();
        let mut out = vec![seen.says(&section.says)];
        for (says, _) in self.moments {
            for said in *says {
                seen.add(&said.marks);
            }
            out.push(seen.says(&section.says));
        }
        // All that it says is said now.
        out.push(vec![true; section.says.len()]);
        out
    }

    /// What the pages of the base say.
    fn base_says(&self) -> Seen {
        Seen::new(self.base.pages.iter().flat_map(|page| &page.parts))
    }

    /// The hash of the bytes of `path` that the words of `section` explain, by
    /// `said`; none when it was not there.
    fn bound(&self, section: &Section, path: &str, said: &[Vec<bool>]) -> Option<&str> {
        let mut bytes: Vec<Option<Option<&str>>> = vec![Some(self.base_bytes(section, path))];
        for (_, files) in self.moments {
            bytes.push(
                files
                    .iter()
                    .find(|held| held.path == path)
                    .map(|held| held.hash.as_deref()),
            );
        }
        bytes.push(Some(self.now.hash(path)));
        let moments: Vec<Moment<'_, Option<&str>>> = said
            .iter()
            .zip(bytes)
            .map(|(says, bytes)| Moment { says, bytes })
            .collect();
        beside(&moments).flatten()
    }

    /// What `path` held when the base's words were written: what a section of
    /// the base has beside it, and else what the base holds. A section the base
    /// left behind its file stays behind it.
    fn base_bytes(&self, section: &Section, path: &str) -> Option<&str> {
        let held = self.base.hash(path);
        let before = |was: &&Section| was.is(&section.page, &section.title);
        self.base
            .sections()
            .filter(before)
            .find_map(|was| was.hash(path))
            .or_else(|| {
                self.base
                    .sections()
                    .filter_map(|was| was.hash(path))
                    .find(|hash| Some(*hash) != held)
            })
            .or(held)
    }

    /// The hash `was`, a section of the base, has beside `path`, and else what
    /// the base holds.
    fn base_hash<'sight>(&'sight self, was: &'sight Section, path: &str) -> Option<&'sight str> {
        was.hash(path).or_else(|| self.base.hash(path))
    }

    /// What the pages say that no moment before now saw, as the event that keeps
    /// it; none when they say nothing new. It is asked of each page that has a
    /// marker, or had one: a section that names nothing yet is read too, so
    /// words cannot wait for their marker.
    pub(crate) fn unseen(&self) -> Option<Event> {
        let is_kept = |page: &&Page| {
            !page.sections.is_empty()
                || self
                    .base
                    .pages
                    .iter()
                    .any(|was| was.path == page.path && !was.sections.is_empty())
                || self
                    .moments
                    .iter()
                    .any(|(says, _)| says.iter().any(|said| said.page == page.path))
        };
        let mut seen = self.base_says();
        for (says, _) in self.moments {
            for said in *says {
                seen.add(&said.marks);
            }
        }
        let mut says = Vec::new();
        for page in self.now.pages.iter().filter(is_kept) {
            for part in &page.parts {
                if let Some(marks) = seen.unseen(part) {
                    says.push(Said {
                        page: page.path.clone(),
                        marks,
                    });
                }
            }
        }
        if says.is_empty() {
            return None;
        }
        let mut held: BTreeMap<&str, Option<&str>> = self
            .base
            .files
            .iter()
            .map(|(path, hash)| (path.as_str(), Some(hash.as_str())))
            .collect();
        for (_, files) in self.moments {
            held.extend(
                files
                    .iter()
                    .map(|file| (file.path.as_str(), file.hash.as_deref())),
            );
        }
        // A file that came since is held at nothing before.
        for path in self.now.files.keys() {
            held.entry(path).or_insert(None);
        }
        let files = held
            .into_iter()
            .filter(|(path, hash)| self.now.hash(path) != *hash)
            .map(|(path, _)| Held {
                path: path.to_owned(),
                hash: self.now.hash(path).map(str::to_owned),
            })
            .collect();
        Some(Event::Explained { says, files })
    }
}

/// `said` as moments of no file.
fn seen<H>(said: &[Vec<bool>]) -> Vec<Moment<'_, H>> {
    said.iter()
        .map(|says| Moment { says, bytes: None })
        .collect()
}

/// Whether `section` says a whole statement that `was` said: it was moved, and
/// kept a part of its words.
fn shares(section: &Section, was: &Section) -> bool {
    was.says.iter().any(|statement| {
        statement.split(' ').count() >= TELLING && section.says.contains(statement)
    })
}
