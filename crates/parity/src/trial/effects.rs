//! What one case did to a copy: the rows, sequences and stored files that differ between two
//! readings of its state, and what its commands did, from their own words.
//!
//! Both are read whole in memory, and only what [`Names`] lets through is given on.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;
use serde_json::Value;

use crate::plain;
use crate::plain::Kept;
use crate::plain::Names;
use crate::results::Bytes;
use crate::results::Effects;
use crate::results::Mail;
use crate::results::Ran;
use crate::results::Row;
use crate::results::Rows;
use crate::trial::snapshot;
use crate::trial::snapshot::Raw;
use crate::trial::snapshot::Stored;

/// The tables whose rows are tokens and the times of requests: how many there are is told.
const COUNTED: [&str; 3] = ["sessions", "cache", "cache_locks"];

/// The columns that hold a queued job, whose data may hold a link.
const JOBS: [(&str, &str); 2] = [("jobs", "payload"), ("failed_jobs", "payload")];

/// The columns told by their digest.
const DIGESTS: [(&str, &str); 1] = [("failed_jobs", "error")];

/// The column of a password's hash.
const HASH: (&str, &str) = ("users", "password");

/// How long a bcrypt hash is.
const BCRYPT: usize = 60;

/// The part of the app that logs a mail, and what it says.
const MAILED: [&str; 2] = ["laravel::mail", "Mail logged "];

/// The fields of a mail's line.
const FIELDS: [&str; 8] = [
    "id",
    "from",
    "to",
    "cc",
    "bcc",
    "subject",
    "attachments",
    "text",
];

/// The levels of a log's lines, and whether one of it is told.
const LEVELS: [(&str, bool); 5] = [
    ("TRACE", false),
    ("DEBUG", false),
    ("INFO", false),
    ("WARN", true),
    ("ERROR", true),
];

/// Why what is not kept is not, by what it is. Another engine's run must say the same.
pub const ASIDE: [(&str, &str); 7] = [
    (
        "users.password",
        "a new salt each time; that it is a bcrypt hash is held",
    ),
    (
        "sessions",
        "tokens, and the times of requests; how many rows is held",
    ),
    (
        "cache",
        "tokens, and the times of requests; how many rows is held",
    ),
    (
        "cache_locks",
        "the owner of a lock is random; how many rows is held",
    ),
    (
        "signatures",
        "the signature of a link; how many there are is held",
    ),
    (
        "jobs.payload",
        "its id and its times; its job and the digest of its data are held",
    ),
    ("times", "how long anything took"),
];

/// The kinds of effect that are recorded.
pub const RECORDS: [&str; 7] = [
    "steps",
    "assertions",
    "commands",
    "mails",
    "rows",
    "sequences",
    "files",
];

/// A state of a copy, as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Its rows and sequences.
    pub raw: Raw,
    /// Its stored files.
    pub files: Vec<Stored>,
}

/// The part of a queued job that is read.
#[derive(Deserialize)]
struct Payload {
    /// The job's name.
    job: String,
    /// What it was given.
    data: Value,
}

/// A command as the preload tells of it.
#[derive(Deserialize)]
pub struct Told {
    /// Its words.
    pub words: Vec<String>,
    /// How many bytes it was given.
    pub input: usize,
    /// How it ended.
    pub exit: Option<i32>,
    /// How long it took.
    pub ms: f64,
    /// What it printed.
    pub out: String,
    /// What it said of errors, and its log.
    pub err: String,
}

impl fmt::Debug for Told {
    /// Tells how much it said, and none of it: it may hold a mail and its link.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Told")
            .field("exit", &self.exit)
            .field("out", &self.out.len())
            .field("err", &self.err.len())
            .finish_non_exhaustive()
    }
}

impl State {
    /// What `after` has that this has not, and the other way round. What could not be kept
    /// is added to `unread`.
    pub fn against(&self, after: &Self, names: &mut Names, unread: &mut Vec<String>) -> Effects {
        let mut effects = Effects::default();
        let tables: BTreeSet<&String> = self
            .raw
            .columns
            .keys()
            .chain(after.raw.columns.keys())
            .collect();
        for table in tables {
            let of = |state: &Self| state.raw.rows.get(table).cloned().unwrap_or_default();
            let (before, after) = (of(self), of(after));
            if COUNTED.contains(&table.as_str()) {
                if before.len() != after.len() {
                    let counts = [before.len(), after.len()];
                    effects.counts.insert(table.clone(), counts);
                }
                continue;
            }
            let mut keeper = Keeper {
                table,
                names: &mut *names,
                unread: &mut *unread,
            };
            let rows = keeper.rows(&before, &after);
            if rows != Rows::default() {
                effects.tables.insert(table.clone(), rows);
            }
        }
        let sequences: BTreeSet<&String> = self
            .raw
            .sequences
            .keys()
            .chain(after.raw.sequences.keys())
            .collect();
        for name in sequences {
            let of = |state: &Self| state.raw.sequences.get(name).copied().flatten();
            let last = [of(self), of(after)];
            if last[0] != last[1] {
                effects.sequences.insert(name.clone(), last);
            }
        }
        effects.files = files(&self.files, &after.files, names);
        effects
    }
}

/// The files that are in one of `before` and `after` alone, or have other bytes.
fn files(
    before: &[Stored],
    after: &[Stored],
    names: &mut Names,
) -> BTreeMap<String, [Option<Bytes>; 2]> {
    let by_path = |all: &[Stored]| -> BTreeMap<String, Bytes> {
        let one = |file: &Stored| {
            let bytes = Bytes {
                size: file.size,
                digest: format!("sha256:{}", file.sha256),
            };
            (format!("{}:{}", file.disk, file.path), bytes)
        };
        all.iter().map(one).collect()
    };
    let (before, after) = (by_path(before), by_path(after));
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let mut found = BTreeMap::new();
    for path in paths {
        let two = [before.get(path).cloned(), after.get(path).cloned()];
        if two[0] != two[1] {
            found.insert(names.numbered(path), two);
        }
    }
    found
}

/// What keeps the rows of one table.
struct Keeper<'case> {
    /// The table.
    table: &'case str,
    /// The names of the run.
    names: &'case mut Names,
    /// What could not be kept.
    unread: &'case mut Vec<String>,
}

impl Keeper<'_> {
    /// The rows that differ between `before` and `after`.
    fn rows(&mut self, before: &[snapshot::Row], after: &[snapshot::Row]) -> Rows {
        let (before, after) = (keyed(before), keyed(after));
        let mut rows = Rows::default();
        let keys: BTreeSet<&(usize, String)> = before.keys().chain(after.keys()).collect();
        for key in keys {
            match (before.get(key), after.get(key)) {
                (Some(one), Some(two)) if one != two => {
                    let (one, two) = (self.row(one), self.row(two));
                    let columns: BTreeSet<&String> = one.keys().chain(two.keys()).collect();
                    let mut changed = BTreeMap::new();
                    for column in columns {
                        let of = |row: &Row| row.get(column).cloned().flatten();
                        let values = [of(&one), of(&two)];
                        if values[0] != values[1] {
                            changed.insert(column.clone(), values);
                        }
                    }
                    if changed.is_empty() {
                        // Another hash, or another id of a job: that it changed is told.
                        changed.insert("(what is not kept)".to_owned(), [None, None]);
                    }
                    rows.changed.insert(self.names.numbered(&key.1), changed);
                }
                (Some(one), None) => {
                    let row = self.row(one);
                    rows.removed.insert(self.names.numbered(&key.1), row);
                }
                (None, Some(two)) => {
                    let row = self.row(two);
                    rows.added.insert(self.names.numbered(&key.1), row);
                }
                _ => {}
            }
        }
        rows
    }

    /// `row` as it is kept.
    fn row(&mut self, row: &snapshot::Row) -> Row {
        let mut kept = Row::new();
        for (column, value) in row {
            let Some(value) = value else {
                kept.insert(column.clone(), None);
                continue;
            };
            let place = (self.table, column.as_str());
            if JOBS.contains(&place) {
                self.job(column, value, &mut kept);
                continue;
            }
            let value = if place == HASH {
                let is_hash = value.starts_with("$2") && value.len() == BCRYPT;
                let word = if is_hash { "<bcrypt>" } else { "<not bcrypt>" };
                Kept::Text(word.to_owned())
            } else if DIGESTS.contains(&place) {
                self.names.digest(value)
            } else {
                self.names.text(value)
            };
            self.missed(column, &value);
            kept.insert(column.clone(), Some(value));
        }
        kept
    }

    /// Adds what is kept of the queued job `value` in `column` to `kept`.
    fn job(&mut self, column: &str, value: &str, kept: &mut Row) {
        let Ok(payload) = serde_json::from_str::<Payload>(value) else {
            self.unread
                .push(format!("{}.{column}: it is no job", self.table));
            kept.insert(column.to_owned(), None);
            return;
        };
        let job = self.names.text(&payload.job);
        let data = self.names.digest(&payload.data.to_string());
        for (part, value) in [("job", job), ("data", data)] {
            let column = format!("{column}.{part}");
            self.missed(&column, &value);
            kept.insert(column, Some(value));
        }
    }

    /// Notes that `value` in `column` was not kept, if it was not.
    fn missed(&mut self, column: &str, value: &Kept) {
        if let Some(what) = value.missing() {
            let what = format!("{}.{column}: it holds {what}", self.table);
            if !self.unread.contains(&what) {
                self.unread.push(what);
            }
        }
    }
}

/// Rows by their id, the shorter first, so that numbers are in their order; by their place
/// when they have none.
fn keyed(rows: &[snapshot::Row]) -> BTreeMap<(usize, String), &snapshot::Row> {
    let key = |(at, row): (usize, _)| {
        let row: &snapshot::Row = row;
        let id = row.get("id").cloned().flatten();
        let id = id.unwrap_or_else(|| format!("at {at}"));
        ((id.len(), id), row)
    };
    rows.iter().enumerate().map(key).collect()
}

impl Told {
    /// What is kept of it. What could not be is added to `unread`.
    pub fn kept(&self, names: &mut Names, unread: &mut Vec<String>) -> Ran {
        let mut miss = |place: &str, kept: Kept| {
            if let Some(what) = kept.missing() {
                unread.push(format!("a command's {place}: it holds {what}"));
            }
            kept
        };
        let words = self
            .words
            .iter()
            .map(|word| miss("words", names.text(word)))
            .collect();
        let (mut said, mut logged, mut mails) = (Vec::new(), Vec::new(), Vec::new());
        let (out, err) = (bare(&self.out), bare(&self.err));
        for line in out.lines().chain(err.lines()) {
            let Some(log) = logged_at(line) else {
                if !line.trim().is_empty() {
                    said.push(miss("lines", names.text(line)));
                }
                continue;
            };
            if line.contains(MAILED[0]) && line.contains(MAILED[1].trim_end()) {
                match mail(line, names) {
                    Some(mail) => {
                        let of = [&mail.to, &mail.cc, &mail.bcc, &mail.subject, &mail.text];
                        for one in of {
                            miss("mail", one.clone());
                        }
                        mails.push(mail);
                    }
                    None => {
                        miss("mail", withheld("a mail that cannot be read"));
                    }
                }
            } else if log.1 {
                logged.push(miss("log", names.digest(log.0)));
            }
        }
        Ran {
            words,
            input: self.input,
            exit: self.exit,
            ms: whole(self.ms),
            said,
            logged,
            mails,
        }
    }

    /// Whether `text` holds what it said, however its white space was changed.
    #[must_use]
    pub fn is_in(&self, text: &str) -> bool {
        let squeezed =
            |text: &str| -> String { bare(text).split_whitespace().collect::<Vec<_>>().join(" ") };
        let said = squeezed(&format!("{}{}", self.out, self.err));
        !said.is_empty() && squeezed(text).contains(&said)
    }
}

/// What stands for a text of which nothing is kept but why.
fn withheld(what: &str) -> Kept {
    Kept::Withheld(plain::Withheld {
        withheld: what.to_owned(),
    })
}

/// Milliseconds, whole.
pub(super) fn whole(ms: f64) -> u64 {
    // A time that long or that short is none.
    let held = std::time::Duration::try_from_secs_f64(ms / 1000.0).unwrap_or_default();
    u64::try_from(held.as_millis()).unwrap_or(u64::MAX)
}

/// `text` without the codes that color it.
pub(super) fn bare(text: &str) -> String {
    let mut parts = text.split("\u{1b}[");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let rest = part.trim_start_matches(|one: char| one.is_ascii_digit() || one == ';');
        // The letter after the numbers ends a code.
        let mut letters = rest.chars();
        letters.next();
        kept.push_str(letters.as_str());
    }
    kept
}

/// What a line of the log says after its time, and whether that is told; none for a line
/// that is not the log's.
fn logged_at(line: &str) -> Option<(&str, bool)> {
    let (time, rest) = line.split_once(' ')?;
    let is_time = plain::Mark::whole(time).is_some_and(|mark| mark.moment().is_some());
    let rest = rest.trim_start();
    let (_, is_told) = LEVELS.iter().find(|(level, _)| rest.starts_with(level))?;
    is_time.then_some((rest, *is_told))
}

/// The mail the `line` of the log tells of, or none when it cannot be read.
fn mail(line: &str, names: &mut Names) -> Option<Mail> {
    let (_, rest) = line.split_once(MAILED[1])?;
    let mut fields: BTreeMap<&str, String> = BTreeMap::new();
    let mut rest = rest;
    while !rest.trim().is_empty() {
        let (name, value) = rest.split_once('=')?;
        let name = name.trim();
        if !FIELDS.contains(&name) {
            return None;
        }
        let (value, after) = field(value)?;
        // A field that is there twice is not one mail's.
        if fields.insert(name, value).is_some() {
            return None;
        }
        rest = after;
    }
    let attachments = fields.remove("attachments")?.parse().ok()?;
    let mut text = |name: &str| fields.remove(name).map(|value| names.text(&value));
    let (to, cc, bcc, subject) = (text("to")?, text("cc")?, text("bcc")?, text("subject")?);
    let text = names.digest(&fields.remove("text")?);
    Some(Mail {
        to,
        cc,
        bcc,
        subject,
        attachments,
        text,
    })
}

/// The value `rest` begins with, and what is after it. It is written as Rust writes a
/// string, or plainly as far as the next field.
fn field(rest: &str) -> Option<(String, &str)> {
    let Some(quoted) = rest.strip_prefix('"') else {
        let next = FIELDS
            .iter()
            .filter_map(|name| rest.find(&format!(" {name}=")))
            .min();
        let (value, after) = rest.split_at_checked(next.unwrap_or(rest.len()))?;
        return Some((value.trim().to_owned(), after));
    };
    let mut value = String::new();
    let mut letters = quoted.chars();
    loop {
        match letters.next()? {
            '"' => return Some((value, letters.as_str())),
            '\\' => value.push(match letters.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                'u' => {
                    let (code, after) = letters.as_str().strip_prefix('{')?.split_once('}')?;
                    letters = after.chars();
                    char::from_u32(u32::from_str_radix(code, 16).ok()?)?
                }
                other => other,
            }),
            other => value.push(other),
        }
    }
}
