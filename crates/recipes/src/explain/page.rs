//! A page of `docs/`: its sections, and the marker by which one names the files
//! it explains.
//!
//! ```markdown
//! ## How long a hold lasts
//!
//! <!-- explains
//! src/actions/hold_vehicle.rs git:9f1c...
//! -->
//! ```

use std::path::Component;
use std::path::Path;

use crate::explain::words;
use crate::explain::words::Line;

/// The word a marker begins with.
const MARK: &str = "explains";

/// What stands before a hash.
const GIT: &str = "git:";

/// A page, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Page {
    /// Its path in the app.
    pub(crate) path: String,
    /// What each part of it says, from one heading to the next, the heading
    /// among it.
    pub(crate) parts: Vec<Vec<String>>,
    /// Its sections that have a marker.
    pub(crate) sections: Vec<Section>,
    /// What is wrong with its markers, each with its line.
    pub(crate) faults: Vec<(usize, String)>,
}

/// A section that names what it explains.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Section {
    /// Its page.
    pub(crate) page: String,
    /// Its heading.
    pub(crate) title: String,
    /// The line of its heading.
    pub(crate) line: usize,
    /// What it says, its heading and each section within it that has a marker
    /// aside.
    pub(crate) says: Vec<String>,
    /// The files it explains.
    pub(crate) sources: Vec<Source>,
    /// The sections it took the place of, each its page and its heading.
    pub(crate) was: Vec<(String, String)>,
}

/// A file a section names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Source {
    /// Its path in the app.
    pub(crate) path: String,
    /// The hash beside it; none before one is recorded.
    pub(crate) hash: Option<String>,
    /// The line it is on.
    pub(crate) line: usize,
}

impl Section {
    /// Whether it is the section `title` of `page`.
    pub(crate) fn is(&self, page: &str, title: &str) -> bool {
        self.page == page && heading(&self.title) == heading(title)
    }

    /// The hash it has beside the file `path`; none when it does not name it,
    /// or has none.
    pub(crate) fn hash(&self, path: &str) -> Option<&str> {
        self.sources
            .iter()
            .find(|source| source.path == path)?
            .hash
            .as_deref()
    }

    /// Whether it names the file `path`.
    pub(crate) fn names(&self, path: &str) -> bool {
        self.sources.iter().any(|source| source.path == path)
    }

    /// How a line names it: `docs/holds.md:3 "How long a hold lasts"`.
    pub(crate) fn place(&self) -> String {
        format!("{}:{} \"{}\"", self.page, self.line, self.title)
    }
}

/// What the heading `title` says.
fn heading(title: &str) -> String {
    let line = Line {
        text: title.to_owned(),
        is_code: false,
    };
    words::joined(&words::statements(&[line]))
}

/// From one heading to the next.
#[derive(Debug, Default)]
struct Part {
    /// The heading's level, text and line; none before the first.
    heading: Option<(usize, String, usize)>,
    /// The lines after it.
    lines: Vec<Line>,
    /// What its marker names.
    marker: Option<Marker>,
}

/// What a marker names.
#[derive(Debug, Default)]
struct Marker {
    /// The files.
    sources: Vec<Source>,
    /// The sections it took the place of.
    was: Vec<(String, String)>,
}

/// Reads `text`, the page at `path`.
pub(crate) fn read(path: &str, text: &str) -> Page {
    let mut faults = Vec::new();
    let parts = parts(text, &mut faults);
    let mut sections = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        let (Some((level, title, line)), Some(marker)) = (&part.heading, &part.marker) else {
            continue;
        };
        let says = words::statements(&own(&parts, at, *level));
        if says.is_empty() {
            faults.push((*line, format!("the section \"{title}\" says nothing")));
        } else if marker.sources.is_empty() {
            faults.push((
                *line,
                format!("the marker of \"{title}\" names no file; write one to a line"),
            ));
        } else {
            sections.push(Section {
                page: path.to_owned(),
                title: title.clone(),
                line: *line,
                says,
                sources: marker.sources.clone(),
                was: marker.was.clone(),
            });
        }
    }
    faults.sort();
    let parts = parts
        .iter()
        .map(|part| {
            let title = part.heading.iter().map(|(_, title, _)| Line {
                text: title.clone(),
                is_code: false,
            });
            // The heading is a statement of its own.
            let blank = Line {
                text: String::new(),
                is_code: false,
            };
            let lines: Vec<Line> = title
                .chain([blank])
                .chain(part.lines.iter().cloned())
                .collect();
            words::statements(&lines)
        })
        .filter(|statements| !statements.is_empty())
        .collect();
    Page {
        path: path.to_owned(),
        parts,
        sections,
        faults,
    }
}

/// The lines of the section that begins at `parts`' `at`, of `level`: to the
/// next heading of its level or above, less each section within it that has a
/// marker, and less the headings.
fn own(parts: &[Part], at: usize, level: usize) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    // The level of the marked section being passed over.
    let mut over: Option<usize> = None;
    for (nth, part) in parts.iter().enumerate().skip(at) {
        let deep = part.heading.as_ref().map_or(0, |(level, _, _)| *level);
        if nth > at {
            if deep <= level {
                break;
            }
            if over.is_some_and(|over| deep > over) {
                continue;
            }
            over = part.marker.is_some().then_some(deep);
            if over.is_some() {
                continue;
            }
            out.push(Line {
                text: String::new(),
                is_code: false,
            });
        }
        out.extend(part.lines.iter().cloned());
    }
    out
}

/// The last line of the section of `text`, a page, whose heading is on the line
/// `line`: the one before the next heading of its level or above.
pub(crate) fn last_line(text: &str, line: usize) -> usize {
    let parts = parts(text, &mut Vec::new());
    let mut headings = parts.iter().filter_map(|part| part.heading.as_ref());
    let own = headings
        .find(|(_, _, at)| *at == line)
        .map_or(0, |(level, _, _)| *level);
    headings
        .find(|(level, _, _)| *level <= own)
        .map_or_else(|| text.lines().count(), |(_, _, at)| at.saturating_sub(1))
}

/// The parts of `text`; what is wrong with a marker is added to `faults`.
fn parts(text: &str, faults: &mut Vec<(usize, String)>) -> Vec<Part> {
    let mut out = vec![Part::default()];
    // The mark that opened the code being read, and how long it is.
    let mut fence: Option<(char, usize)> = None;
    // The comment being read, and the line it began on.
    let mut comment: Option<(usize, String)> = None;
    for (nth, line) in text.lines().enumerate() {
        let number = nth.saturating_add(1);
        if comment.is_none() {
            let marks = fenced(line);
            if let Some((mark, long)) = fence {
                let closes = marks
                    .is_some_and(|(other, length, bare)| other == mark && length >= long && bare);
                if closes {
                    fence = None;
                } else {
                    add(&mut out, line, true);
                }
                continue;
            }
            if let Some((mark, long, _)) = marks {
                fence = Some((mark, long));
                continue;
            }
            if let Some((level, title)) = titled(line) {
                out.push(Part {
                    heading: Some((level, title, number)),
                    ..Part::default()
                });
                continue;
            }
        }
        let shown = shown(line, number, &mut comment, &mut out, faults);
        add(&mut out, &shown, false);
    }
    if let Some((line, text)) = comment
        && is_marker(&text)
    {
        faults.push((line, "the marker is not closed with `-->`".to_owned()));
    }
    out
}

/// Adds `text` to the last of `parts`.
fn add(parts: &mut [Part], text: &str, is_code: bool) {
    if let Some(part) = parts.last_mut() {
        part.lines.push(Line {
            text: text.to_owned(),
            is_code,
        });
    }
}

/// What a reader sees of `line`, whose place is `number`: all but its comments.
/// A comment that ends in it and is a marker is given to the last of `parts`.
fn shown(
    line: &str,
    number: usize,
    comment: &mut Option<(usize, String)>,
    parts: &mut [Part],
    faults: &mut Vec<(usize, String)>,
) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        if let Some((began, text)) = comment.take() {
            let Some((last, after)) = rest.split_once("-->") else {
                *comment = Some((began, format!("{text}{rest}\n")));
                return out;
            };
            let whole = format!("{text}{last}");
            if is_marker(&whole) {
                mark(began, &whole, out.trim().is_empty(), parts, faults);
            }
            rest = after;
        } else {
            let Some((before, after)) = rest.split_once("<!--") else {
                out.push_str(rest);
                return out;
            };
            out.push_str(before);
            // Within a span of code it is shown.
            if out.matches('`').count() % 2 == 1 {
                out.push_str("<!--");
            } else {
                *comment = Some((number, String::new()));
            }
            rest = after;
        }
    }
}

/// Whether the comment `text` is a marker.
fn is_marker(text: &str) -> bool {
    text.split_whitespace().next() == Some(MARK)
}

/// Reads the marker `text`, which began on the line `began`, for the last of
/// `parts`. `is_first` says whether its line shows nothing before it.
fn mark(
    began: usize,
    text: &str,
    is_first: bool,
    parts: &mut [Part],
    faults: &mut Vec<(usize, String)>,
) {
    let Some(part) = parts.last_mut() else {
        return;
    };
    let under = part.lines.iter().all(|line| line.text.trim().is_empty());
    if part.heading.is_none() || !under || !is_first || part.marker.is_some() {
        faults.push((
            began,
            "a marker stands right under its section's heading (`## ...`), one to a section"
                .to_owned(),
        ));
        return;
    }
    let mut marker = Marker::default();
    for (nth, line) in text.lines().enumerate() {
        let number = began.saturating_add(nth);
        let line = line.trim();
        let line = if nth == 0 {
            line.strip_prefix(MARK).unwrap_or(line).trim()
        } else {
            line
        };
        if line.is_empty() || line == MARK {
            continue;
        }
        let read = match line.strip_prefix("was ") {
            Some(was) => replaced(was).map(|was| marker.was.push(was)),
            None => source(line, number).and_then(|source| {
                if marker.sources.iter().any(|one| one.path == source.path) {
                    return Err(format!("the marker names `{}` twice", source.path));
                }
                marker.sources.push(source);
                Ok(())
            }),
        };
        if let Err(fault) = read {
            faults.push((number, fault));
        }
    }
    part.marker = Some(marker);
}

/// The section `text` names: `docs/desk.md "What the desk sees"`.
fn replaced(text: &str) -> Result<(String, String), String> {
    text.split_once(" \"")
        .and_then(|(page, title)| {
            Some((page.trim().to_owned(), title.strip_suffix('"')?.to_owned()))
        })
        .ok_or_else(|| {
            format!("`was {text}` is not `was <page> \"<heading>\"`, the section this one replaces")
        })
}

/// The file `text` names, on the line `line`.
fn source(text: &str, line: usize) -> Result<Source, String> {
    let (path, hash) = match text.rsplit_once(char::is_whitespace) {
        Some((path, last)) if last.starts_with(GIT) => {
            let hash = last.strip_prefix(GIT).unwrap_or_default();
            let is_hash = matches!(hash.len(), 40 | 64)
                && hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
            if !is_hash {
                return Err(format!(
                    "`{last}` is no hash; leave it out, and `ignibyte wiki record` writes it"
                ));
            }
            (path.trim_end(), Some(hash.to_owned()))
        }
        _ => (text, None),
    };
    let is_plain = !path.contains('\\')
        && !path.contains("//")
        && !path.ends_with('/')
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && !path.starts_with("./")
        && !path.contains("/./");
    if is_plain {
        Ok(Source {
            path: path.to_owned(),
            hash,
            line,
        })
    } else {
        Err(format!(
            "`{path}` is no path in the app, such as `src/app.rs`"
        ))
    }
}

/// The mark that opens or closes code in `line`, how long it is, and whether
/// nothing follows it.
fn fenced(line: &str) -> Option<(char, usize, bool)> {
    let line = line.trim();
    let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let rest = line.trim_start_matches(mark);
    let long = line.len().saturating_sub(rest.len());
    (long >= 3 && !rest.contains('`')).then_some((mark, long, rest.is_empty()))
}

/// The level and the text of the heading `line` is.
fn titled(line: &str) -> Option<(usize, String)> {
    let text = line.trim_start_matches(' ');
    let rest = text.trim_start_matches('#');
    let level = text.len().saturating_sub(rest.len());
    let indent = line.len().saturating_sub(text.len());
    let is_heading = (1..=6).contains(&level)
        && indent <= 3
        && (rest.is_empty() || rest.starts_with([' ', '\t']));
    let title = rest.trim();
    // A closing `##` is no part of it.
    let title = title
        .rsplit_once(' ')
        .filter(|(_, last)| last.chars().all(|c| c == '#'))
        .map_or(title, |(title, _)| title.trim_end());
    is_heading.then(|| (level, title.to_owned()))
}

/// `text`, a page's, with each of `hashes`, a source and what its file holds,
/// written beside its path. Nothing else of the page changes.
pub(crate) fn recorded(text: &str, hashes: &[(&Source, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    for (nth, line) in text.split_inclusive('\n').enumerate() {
        let number = nth.saturating_add(1);
        let written = hashes
            .iter()
            .find(|(source, _)| source.line == number)
            .and_then(|(source, hash)| {
                let (before, after) = line.split_once(source.path.as_str())?;
                let rest = after.trim_start_matches([' ', '\t']);
                let rest = match rest.strip_prefix(GIT) {
                    Some(old) => old.trim_start_matches(|c: char| c.is_ascii_hexdigit()),
                    None => after,
                };
                Some(format!("{before}{} {GIT}{hash}{rest}", source.path))
            });
        out.push_str(written.as_deref().unwrap_or(line));
    }
    out
}
