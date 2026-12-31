//! Text as a run keeps it: whole where anyone may read it, and by the digest of its words
//! where it may hold a link or what a person wrote.
//!
//! [`Cut`] parts a text into its words and its marked places, which are what differs from
//! run to run: a random name, a time, and the app's own address. A digest is of the words
//! alone, and the marked places stand beside it, so that a comparison is as strict with a
//! digest as it is with a text.
//!
//! No random name is ever kept: [`Names`] gives each a number, in the order a run meets
//! them, and that is what is written.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde::Serialize;

use crate::digest;
use crate::trial::scan;

/// The addresses the app has in a run, whose port is free each time.
const HOSTS: [&str; 2] = ["127.0.0.1:", "localhost:"];

/// What a link's signature stands after.
const SIGNATURE: &str = "signature=";

/// What is written for a signature.
const DROPPED: &str = "<dropped>";

/// The lengths of a UUID's parts.
const UUID: [usize; 5] = [8, 4, 4, 4, 12];

/// How many hex digits the scenarios' own random names have.
const TAG: usize = 12;

/// The lengths a longer random name may have.
const NAME: std::ops::RangeInclusive<usize> = 32..=64;

/// What a random name is kept as begins with this, and ends with `>`.
const NUMBERED: &str = "<name ";

/// What is said of a text with a private value.
const PRIVATE: &str = "a private value of the set";

/// The first year and the last a count since 1970 is taken for a time in.
const YEARS: std::ops::RangeInclusive<i16> = 2020..=2040;

/// How long a moment is written up to its seconds.
const MOMENT: usize = 19;

/// What a marked place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A random name.
    Name,
    /// A time.
    Time,
    /// The app's own address.
    Own,
}

/// A marked place of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// What it is.
    pub kind: Kind,
    /// Its text.
    pub text: String,
}

/// A text, parted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    /// What stands before, between and after the marked places: one more than those.
    pub words: Vec<String>,
    /// The marked places, in order.
    pub marks: Vec<Mark>,
}

/// A text as a run keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Kept {
    /// The text itself.
    Text(String),
    /// Its words by their digest.
    Digest(Digest),
    /// Nothing of it but what it holds that may not be kept.
    Withheld(Withheld),
}

/// The words of a text by their digest, with its marked places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Digest {
    /// `sha256:` and the digest of [`Cut::plain`].
    pub words: String,
    /// The text of each marked place, in order.
    pub marks: Vec<String>,
    /// How many signatures of a link were dropped from it.
    pub signatures: usize,
}

/// What is said of a text that may not be kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Withheld {
    /// What it holds.
    pub withheld: String,
}

impl Mark {
    /// The marked place that is the whole of `text`, or none.
    #[must_use]
    pub fn whole(text: &str) -> Option<Self> {
        let (kind, size) = at(text)?;
        (size == text.len()).then(|| Self {
            kind,
            text: text.to_owned(),
        })
    }

    /// The moment it is, if it is a time.
    #[must_use]
    pub fn moment(&self) -> Option<Timestamp> {
        if self.kind != Kind::Time {
            return None;
        }
        counted(&self.text).or_else(|| written(&self.text))
    }
}

impl Cut {
    /// Parts `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let (mut words, mut marks) = (Vec::new(), Vec::new());
        let (mut word, mut rest) = (String::new(), text);
        while let Some(first) = rest.chars().next() {
            if let Some((kind, size)) = at(rest)
                && let Some((mark, after)) = rest.split_at_checked(size)
            {
                words.push(std::mem::take(&mut word));
                marks.push(Mark {
                    kind,
                    text: mark.to_owned(),
                });
                rest = after;
                continue;
            }
            // No mark begins in the middle of a run of letters and digits.
            let size = run(rest).max(first.len_utf8());
            let (run, after) = rest.split_at_checked(size).unwrap_or((rest, ""));
            word.push_str(run);
            rest = after;
        }
        words.push(word);
        Self { words, marks }
    }

    /// Its words, with the kind of each marked place in its stead.
    #[must_use]
    pub fn plain(&self) -> String {
        let mut text = String::new();
        for (at, word) in self.words.iter().enumerate() {
            text.push_str(word);
            if let Some(mark) = self.marks.get(at) {
                text.push('\0');
                text.push_str(match mark.kind {
                    Kind::Name => "name",
                    Kind::Time => "time",
                    Kind::Own => "own",
                });
                text.push('\0');
            }
        }
        text
    }
}

impl Kept {
    /// What stands for a text that holds `what`.
    fn withheld(what: &str) -> Self {
        Self::Withheld(Withheld {
            withheld: what.to_owned(),
        })
    }

    /// What it holds that kept it back, or none.
    #[must_use]
    pub fn missing(&self) -> Option<&str> {
        match self {
            Self::Withheld(one) => Some(&one.withheld),
            Self::Text(_) | Self::Digest(_) => None,
        }
    }
}

/// The random names of a run, and what may not be kept of it.
#[derive(Default)]
pub struct Names {
    /// What no file may hold.
    secrets: Vec<String>,
    /// The machine's own folders, each with what is written for it, the longest first.
    places: Vec<(String, String)>,
    /// Each random name, with its number.
    numbers: BTreeMap<String, usize>,
}

impl fmt::Debug for Names {
    /// Tells how many it has, and none of them.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Names")
            .field("numbers", &self.numbers.len())
            .finish_non_exhaustive()
    }
}

impl Names {
    /// None yet, of a run whose files may not hold `secrets`.
    #[must_use]
    pub fn new(secrets: Vec<String>) -> Self {
        Self {
            secrets,
            ..Self::default()
        }
    }

    /// Keeps back `secrets` too, and writes a word for each of the folders `places`.
    pub fn keep_back(&mut self, secrets: Vec<String>, places: Vec<(String, String)>) {
        self.secrets.extend(secrets);
        self.places.extend(places);
        self.places
            .sort_by_key(|(place, _)| std::cmp::Reverse(place.len()));
        self.places.dedup();
    }

    /// `text` with a word for each of the machine's own folders.
    fn placed(&self, text: &str) -> String {
        let one = |text: String, (place, word): &(String, String)| text.replace(place, word);
        self.places.iter().fold(text.to_owned(), one)
    }

    /// Whether `text` has a private value, which is looked for before anything is numbered.
    fn is_private(&self, text: &str) -> bool {
        let is_in = |one: &String| !one.is_empty() && text.contains(one.as_str());
        self.secrets.iter().any(is_in)
    }

    /// `text` with a number for each random name.
    pub fn numbered(&mut self, text: &str) -> String {
        let cut = Cut::new(text);
        let mut told = String::new();
        for (at, word) in cut.words.iter().enumerate() {
            told.push_str(word);
            if let Some(mark) = cut.marks.get(at) {
                told.push_str(&self.mark(mark));
            }
        }
        told
    }

    /// What is written for `mark`: a number for a random name, and any other as it is.
    fn mark(&mut self, mark: &Mark) -> String {
        if mark.kind != Kind::Name || mark.text.starts_with(NUMBERED) {
            return mark.text.clone();
        }
        let next = self.numbers.len() + 1;
        // One typed in capitals is the same name.
        let name = mark.text.to_lowercase();
        let number = *self.numbers.entry(name).or_insert(next);
        format!("{NUMBERED}{number}>")
    }

    /// `text` as anyone may read it, or what it holds that may not be kept.
    pub fn text(&mut self, text: &str) -> Kept {
        if self.is_private(text) {
            return Kept::withheld(PRIVATE);
        }
        let told = self.numbered(&self.placed(text));
        match scan::found(&told, &self.secrets) {
            Some(what) => Kept::withheld(what),
            None => Kept::Text(told),
        }
    }

    /// The digest of the words of `text`, with no signature of a link in it. A time is told
    /// as the moment it is, however it was written.
    pub fn digest(&mut self, text: &str) -> Kept {
        if self.is_private(text) {
            return Kept::withheld(PRIVATE);
        }
        let (text, signatures) = unsigned(&self.placed(text));
        let cut = Cut::new(&text);
        let mut marks = Vec::new();
        for mark in &cut.marks {
            marks.push(match mark.moment() {
                Some(moment) => moment.to_string(),
                None => self.mark(mark),
            });
        }
        Kept::Digest(Digest {
            words: declared(cut.plain().as_bytes()),
            marks,
            signatures,
        })
    }

    /// `text` as anyone may read it, with the kind of each word in it that may not be kept in
    /// that word's stead. It says whether there was one.
    pub fn clean(&mut self, text: &str) -> (String, bool) {
        let is_edge =
            |one: char| one.is_whitespace() || matches!(one, '"' | '\'' | '`' | '<' | '>');
        let mut told = String::new();
        let mut is_changed = false;
        for piece in self.placed(text).split_inclusive(is_edge) {
            let word = piece.trim_end_matches(is_edge);
            let edge = piece.get(word.len()..).unwrap_or_default();
            let kept = self.text(word);
            if let Some(what) = kept.missing() {
                is_changed = true;
                told.push('(');
                told.push_str(what);
                told.push(')');
            } else if let Kept::Text(word) = kept {
                told.push_str(&word);
            }
            told.push_str(edge);
        }
        match scan::found(&told, &self.secrets) {
            Some(what) => (format!("(withheld: it holds {what})"), true),
            None => (told, is_changed),
        }
    }

    /// The JSON `value` with a number for each random name in its texts. A digest, which
    /// stands under `sha256`, stays.
    pub fn json(&mut self, value: &mut serde_json::Value) {
        use serde_json::Value;
        match value {
            Value::String(text) => *text = self.numbered(text),
            Value::Array(all) => {
                for one in all {
                    self.json(one);
                }
            }
            Value::Object(all) => {
                for (_, one) in all.iter_mut().filter(|(name, _)| *name != "sha256") {
                    self.json(one);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    /// What `text` holds that may not be kept, or none.
    #[must_use]
    pub fn found(&self, text: &str) -> Option<&'static str> {
        scan::found(text, &self.secrets)
    }
}

/// The SHA-256 of `bytes` as every file of a run writes one.
#[must_use]
pub fn declared(bytes: &[u8]) -> String {
    format!("sha256:{}", digest::of(bytes))
}

/// Whether `text` is written as [`declared`] writes a digest.
#[must_use]
pub fn is_declared(text: &str) -> bool {
    text.strip_prefix("sha256:").is_some_and(digest::is_one)
}

/// `text` without the signature of any link, and how many there were.
fn unsigned(text: &str) -> (String, usize) {
    let mut parts = text.split(SIGNATURE);
    let mut kept = parts.next().unwrap_or_default().to_owned();
    let mut count = 0;
    for part in parts {
        let (_, rest) = part.split_at_checked(run(part)).unwrap_or(("", part));
        kept.push_str(SIGNATURE);
        kept.push_str(DROPPED);
        kept.push_str(rest);
        count += 1;
    }
    (kept, count)
}

/// How many letters and digits of ASCII `text` begins with.
fn run(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_alphanumeric).count()
}

/// The marked place `text` begins with, and how long it is.
fn at(text: &str) -> Option<(Kind, usize)> {
    if let Some(rest) = text.strip_prefix(NUMBERED) {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let is_one = digits > 0 && rest.get(digits..).is_some_and(|rest| rest.starts_with('>'));
        return is_one.then_some((Kind::Name, NUMBERED.len() + digits + 1));
    }
    let sized = [
        (Kind::Time, moment(text)),
        (Kind::Own, own(text)),
        (Kind::Name, uuid(text)),
    ];
    if let Some((kind, Some(size))) = sized.into_iter().find(|(_, size)| size.is_some()) {
        return Some((kind, size));
    }
    let size = run(text);
    let word = text.get(..size)?;
    if counted(word).is_some() {
        return Some((Kind::Time, size));
    }
    let is_tag = size == TAG && word.bytes().all(|byte| byte.is_ascii_hexdigit());
    // A long word of letters alone is a word.
    let is_long = NAME.contains(&size) && word.bytes().any(|byte| byte.is_ascii_digit());
    (is_tag || is_long).then_some((Kind::Name, size))
}

/// How long the moment is that `text` begins with, as `2026-10-24T12:00:00.5Z`.
fn moment(text: &str) -> Option<usize> {
    let head = text.get(..MOMENT)?;
    let is_right = head.bytes().enumerate().all(|(at, byte)| match at {
        4 | 7 => byte == b'-',
        10 => byte == b'T' || byte == b' ',
        13 | 16 => byte == b':',
        _ => byte.is_ascii_digit(),
    });
    if !is_right || written(head).is_none() {
        return None;
    }
    let mut size = MOMENT;
    let rest = text.get(size..)?;
    if let Some(part) = rest.strip_prefix('.') {
        let digits = part.bytes().take_while(u8::is_ascii_digit).count();
        size += if digits == 0 { 0 } else { digits + 1 };
    }
    let rest = text.get(size..)?;
    let zone = ["Z", "+00:00"]
        .into_iter()
        .find(|zone| rest.starts_with(zone));
    size += zone.map_or(0, str::len);
    (run(text.get(size..)?) == 0).then_some(size)
}

/// The moment `text` is, in UTC, or none.
fn written(text: &str) -> Option<Timestamp> {
    let bare = text.trim_end_matches("+00:00").trim_end_matches('Z');
    let civil: DateTime = bare.replace(' ', "T").parse().ok()?;
    TimeZone::UTC.to_timestamp(civil).ok()
}

/// The moment `text` counts to in seconds, milliseconds or microseconds since 1970, or none.
fn counted(text: &str) -> Option<Timestamp> {
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let count: i64 = text.parse().ok()?;
    let moment = match text.len() {
        10 => Timestamp::from_second(count),
        13 => Timestamp::from_millisecond(count),
        16 => Timestamp::from_microsecond(count),
        _ => return None,
    };
    let moment = moment.ok()?;
    let year = TimeZone::UTC.to_datetime(moment).year();
    YEARS.contains(&year).then_some(moment)
}

/// How long the app's own address is that `text` begins with.
fn own(text: &str) -> Option<usize> {
    let host = HOSTS.into_iter().find(|host| text.starts_with(host))?;
    let port = text.get(host.len()..)?;
    let digits = port.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && run(port) == digits).then_some(host.len() + digits)
}

/// How long the UUID is that `text` begins with.
fn uuid(text: &str) -> Option<usize> {
    let mut size = 0;
    for (at, part) in UUID.into_iter().enumerate() {
        if at > 0 {
            text.get(size..)?.strip_prefix('-')?;
            size += 1;
        }
        let rest = text.get(size..)?;
        let is_part =
            run(rest) == part && rest.bytes().take(part).all(|byte| byte.is_ascii_hexdigit());
        if !is_part {
            return None;
        }
        size += part;
    }
    Some(size)
}
