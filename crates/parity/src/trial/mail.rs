//! What a copy's mail shows, with none of its text.
//!
//! The app's `log` mailer writes a mail as a line of its log, whose format is JSON for a
//! copy's commands. The text may hold a signed link, so nothing here gives it: of the one
//! mail the fixture names, its day and how often each of the fixture's own words is there.

use std::fmt;

use jiff::civil::Date;
use serde::Deserialize;

use crate::trial::fixture::Reminder;
use crate::trial::owned::is_copy;

/// The part of the app that logs a mail.
const TARGET: &str = "laravel::mail";

/// What each copy's own words in a mail begin with, before its name.
const MARK: &str = "parity-";

/// What an item of a list begins with in a mail's text.
const ITEM: &str = "- ";

/// A line of the log.
#[derive(Debug, Deserialize)]
struct Line {
    /// The part that wrote it.
    target: String,
    /// What it says of itself.
    #[serde(default)]
    fields: Fields,
}

/// The fields of a mail's line that are read.
#[derive(Debug, Default, Deserialize)]
struct Fields {
    /// To whom it is.
    to: Option<String>,
    /// Its subject.
    subject: Option<String>,
    /// Its text.
    text: Option<String>,
}

/// A mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    /// The address it is to.
    pub to: String,
    /// Its subject.
    pub subject: String,
    /// The copies whose mark its text has.
    pub marks: Vec<String>,
    /// What its list tells, of the fixture's reminder alone.
    pub list: Option<List>,
}

/// What the list of the fixture's reminder tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// The day it says, or none when it says none or more than one.
    pub day: Option<Date>,
    /// How many of its items are each title, by the fixture's words.
    pub titles: Vec<(String, usize)>,
    /// How many are anything else.
    pub others: usize,
}

impl fmt::Display for Mail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let marks = if self.marks.is_empty() {
            "none".to_owned()
        } else {
            self.marks.join(", ")
        };
        write!(f, "mail to {}: {}; marks: {marks}", self.to, self.subject)?;
        let Some(list) = &self.list else {
            return Ok(());
        };
        match list.day {
            Some(day) => write!(f, "; day: {day}")?,
            None => f.write_str("; day: none")?,
        }
        for (title, count) in &list.titles {
            write!(f, "; {title}: {count}")?;
        }
        write!(f, "; others: {}", list.others)
    }
}

/// Every mail `log` tells of, in its order, with the list of each that is a `reminder`.
#[must_use]
pub fn read(log: &str, reminder: &Reminder) -> Vec<Mail> {
    log.lines()
        .filter_map(|line| mail(line, reminder))
        .collect()
}

/// The mail of one line, or none when it tells of none.
fn mail(line: &str, reminder: &Reminder) -> Option<Mail> {
    let line: Line = serde_json::from_str(line).ok()?;
    let (to, subject) = (line.fields.to?, line.fields.subject?);
    if line.target != TARGET {
        return None;
    }
    let text = line.fields.text.unwrap_or_default();
    // An address is written alone, or after a name as `Name <address>`.
    let address = to.rsplit_once('<').map_or(to.as_str(), |(_, rest)| rest);
    Some(Mail {
        to: address.trim_end_matches('>').to_owned(),
        marks: marks(&text),
        list: (subject == reminder.subject).then(|| list(&text, reminder)),
        subject,
    })
}

/// What the list in `text` tells: the day of the line before it, and its items by the
/// titles of `reminder`, each of which stands with a copy's mark.
fn list(text: &str, reminder: &Reminder) -> List {
    let (before, after) = reminder.day.split_once("{day}").unwrap_or_default();
    let lines = || text.lines().map(str::trim);
    let days: Vec<&str> = lines()
        .filter_map(|line| line.strip_prefix(before)?.strip_suffix(after))
        .collect();
    let items: Vec<&str> = lines().filter_map(|line| line.strip_prefix(ITEM)).collect();
    let is_marked = |item: &str, title: &str| {
        let mark = item
            .strip_prefix(title)
            .and_then(|rest| rest.strip_prefix(' '));
        let copy = mark.and_then(|mark| mark.strip_prefix(MARK));
        copy.is_some_and(is_copy)
    };
    let count = |title: &String| items.iter().filter(|item| is_marked(item, title)).count();
    let titles: Vec<(String, usize)> = reminder
        .titles
        .iter()
        .map(|title| (title.clone(), count(title)))
        .collect();
    let known: usize = titles.iter().map(|(_, count)| count).sum();
    List {
        day: match days.as_slice() {
            [day] => day.parse().ok(),
            _ => None,
        },
        titles,
        others: items.len().saturating_sub(known),
    }
}

/// The copies whose mark `text` has, each once, in order.
fn marks(text: &str) -> Vec<String> {
    let mut found: Vec<String> = text
        .split(MARK)
        .skip(1)
        .map(|rest| rest.chars().take_while(char::is_ascii_lowercase).collect())
        .filter(|name: &String| !name.is_empty())
        .collect();
    found.sort();
    found.dedup();
    found
}
