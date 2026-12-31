//! A run's record: one line of JSON for each event, each with the hash of
//! itself and of the line before.

use crate::broken::Broken;
use crate::chain::Chain;
use crate::event::Event;
use crate::run::Run;

/// A record, read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log {
    /// The run as the record leaves it; none when it has no line.
    run: Option<Run>,
    /// Its lines.
    chain: Chain<Event>,
}

impl Log {
    /// The record whose text is `text`.
    ///
    /// # Errors
    ///
    /// [`Broken::Line`] for the first line that is not what the engine wrote
    /// there, and the law an event breaks.
    pub fn read(text: &str) -> Result<Self, Broken> {
        let mut run = None;
        let chain = Chain::read_by(text, |event| {
            run = Some(Run::after(run.take(), event)?);
            Ok(())
        })?;
        Ok(Self { run, chain })
    }

    /// Adds `event`, which happened at `at`, and answers its line, without a
    /// line break.
    ///
    /// # Errors
    ///
    /// The law the event breaks; the record is then as it was.
    pub fn add(&mut self, at: &str, event: Event) -> Result<String, Broken> {
        let run = Run::after(self.run.clone(), &event)?;
        let line = self.chain.add(at, event)?;
        self.run = Some(run);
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
        self.chain.events()
    }

    /// The hash of the last line; none when nothing is recorded.
    #[must_use]
    pub fn last(&self) -> Option<&str> {
        self.chain.last()
    }

    /// The hash of each line, in their order.
    #[must_use]
    pub fn hashes(&self) -> &[String] {
        self.chain.hashes()
    }

    /// Which attempt the record is in, from 1: each reopening begins another, and so does
    /// a run that begins again after it was abandoned. No two of a record have one number.
    #[must_use]
    pub fn attempt(&self) -> usize {
        let begins = |event: &Event| matches!(event, Event::Begun { .. } | Event::Reopened { .. });
        self.events()
            .iter()
            .filter(|(_, event)| begins(event))
            .count()
    }
}
