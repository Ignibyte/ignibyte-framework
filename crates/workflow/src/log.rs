//! A run's record: one line of JSON for each event, each with the hash of
//! itself and of the line before.

use serde::Deserialize;
use serde::Serialize;

use crate::broken::Broken;
use crate::digest::digest;
use crate::event::Event;
use crate::run::Run;

/// What the first line has for the hash of the one before.
const FIRST: &str = "none";

/// One line of a record, less its hash.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct Entry {
    /// When, in UTC, as RFC 3339.
    at: String,
    /// What happened.
    #[serde(flatten)]
    event: Event,
    /// The hash of the line before.
    previous: String,
}

impl Entry {
    /// The line, and its hash.
    ///
    /// # Errors
    ///
    /// [`Broken::Line`] with `line` when it is not JSON, which an event's
    /// fields always are.
    fn sealed(&self, line: usize) -> Result<(String, String), Broken> {
        let text = serde_json::to_string(self).map_err(|_| Broken::Line(line))?;
        let hash = digest(&text);
        let open = text.strip_suffix('}').unwrap_or(&text);
        Ok((format!("{open},\"hash\":\"{hash}\"}}"), hash))
    }
}

/// A record, read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log {
    /// The run as the record leaves it; none when it has no line.
    run: Option<Run>,
    /// Each event with when it happened, the oldest first.
    events: Vec<(String, Event)>,
    /// The last line's hash.
    last: Option<String>,
}

impl Log {
    /// The record whose text is `text`.
    ///
    /// # Errors
    ///
    /// [`Broken::Line`] for the first line that is not what the engine wrote
    /// there, and the law an event breaks.
    pub fn read(text: &str) -> Result<Self, Broken> {
        let mut log = Self::default();
        for (nth, line) in text.lines().enumerate() {
            let number = nth.saturating_add(1);
            let entry: Entry = serde_json::from_str(line).map_err(|_| Broken::Line(number))?;
            // Written again, it is the same line: nothing in it is unread,
            // and its hash and its place are right.
            if log.add(&entry.at, entry.event)? != line {
                return Err(Broken::Line(number));
            }
        }
        if text.is_empty() || text.ends_with('\n') {
            Ok(log)
        } else {
            Err(Broken::Line(log.events.len()))
        }
    }

    /// Adds `event`, which happened at `at`, and answers its line, without a
    /// line break.
    ///
    /// # Errors
    ///
    /// The law the event breaks; the record is then as it was.
    pub fn add(&mut self, at: &str, event: Event) -> Result<String, Broken> {
        let run = Run::after(self.run.clone(), &event)?;
        let entry = Entry {
            at: at.to_owned(),
            event,
            previous: self.last.clone().unwrap_or_else(|| FIRST.to_owned()),
        };
        let (line, hash) = entry.sealed(self.events.len().saturating_add(1))?;
        self.run = Some(run);
        self.last = Some(hash);
        self.events.push((entry.at, entry.event));
        Ok(line)
    }

    /// The run as the record leaves it; none when nothing is recorded.
    #[must_use]
    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    /// Each event with when it happened, the oldest first.
    #[must_use]
    pub fn events(&self) -> &[(String, Event)] {
        &self.events
    }
}
