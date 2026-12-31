//! Lines of JSON, one for each thing that happened, each with the hash of itself and of
//! the line before. A run's [`Log`](crate::Log) is one, and so are the files beside it:
//! its reviews and what its tests saw.

use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::broken::Broken;
use crate::digest;

/// What the first line has for the hash of the one before.
const FIRST: &str = "none";

/// One line, less its hash.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
struct Entry<E> {
    /// When, in UTC, as RFC 3339.
    at: String,
    /// What happened.
    #[serde(flatten)]
    event: E,
    /// The hash of the line before.
    previous: String,
}

impl<E: Serialize> Entry<E> {
    /// The line, and its hash.
    ///
    /// # Errors
    ///
    /// [`Broken::Line`] with `line` when it is not JSON, which an event's
    /// fields always are.
    fn sealed(&self, line: usize) -> Result<(String, String), Broken> {
        let text = serde_json::to_string(self).map_err(|_| Broken::Line(line))?;
        let hash = digest::digest(&text);
        let open = text.strip_suffix('}').unwrap_or(&text);
        Ok((format!("{open},\"hash\":\"{hash}\"}}"), hash))
    }
}

/// Chained lines, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain<E> {
    /// Each event with when it happened, the oldest first.
    events: Vec<(String, E)>,
    /// The hash of each line.
    hashes: Vec<String>,
}

impl<E> Default for Chain<E> {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            hashes: Vec::new(),
        }
    }
}

impl<E> Chain<E> {
    /// Each event with when it happened, the oldest first.
    #[must_use]
    pub fn events(&self) -> &[(String, E)] {
        &self.events
    }

    /// The hash of the last line; none when there is no line.
    #[must_use]
    pub fn last(&self) -> Option<&str> {
        self.hashes.last().map(String::as_str)
    }

    /// The hash of each line, in their order.
    #[must_use]
    pub fn hashes(&self) -> &[String] {
        &self.hashes
    }
}

impl<E: Serialize> Chain<E> {
    /// Adds `event`, which happened at `at`, and answers its line, without a
    /// line break.
    ///
    /// # Errors
    ///
    /// [`Broken::Line`] when the event is not JSON; the chain is then as it was.
    pub fn add(&mut self, at: &str, event: E) -> Result<String, Broken> {
        let entry = Entry {
            at: at.to_owned(),
            event,
            previous: self.last().unwrap_or(FIRST).to_owned(),
        };
        let (line, hash) = entry.sealed(self.events.len().saturating_add(1))?;
        self.hashes.push(hash);
        self.events.push((entry.at, entry.event));
        Ok(line)
    }
}

impl<E: Serialize + DeserializeOwned> Chain<E> {
    /// The chain whose text is `text`.
    ///
    /// # Errors
    ///
    /// [`Broken::Line`] for the first line that is not what was written there.
    pub fn read(text: &str) -> Result<Self, Broken> {
        Self::read_by(text, |_| Ok(()))
    }

    /// The chain whose text is `text`, when `law` lets each event of it follow.
    ///
    /// # Errors
    ///
    /// What `law` returns of an event, and [`Broken::Line`] for the first line that is
    /// not what was written there.
    pub fn read_by(
        text: &str,
        mut law: impl FnMut(&E) -> Result<(), Broken>,
    ) -> Result<Self, Broken> {
        let mut chain = Self::default();
        let lines = text.lines().enumerate();
        for (nth, line) in lines {
            let number = nth.saturating_add(1);
            let entry: Entry<E> = serde_json::from_str(line).map_err(|_| Broken::Line(number))?;
            law(&entry.event)?;
            // Written again, it is the same line: nothing in it is unread,
            // and its hash and its place are right.
            if chain.add(&entry.at, entry.event)? != line {
                return Err(Broken::Line(number));
            }
        }
        if text.is_empty() || text.ends_with('\n') {
            Ok(chain)
        } else {
            Err(Broken::Line(chain.events.len()))
        }
    }
}
