//! The run that is open, as far as what its plan rests on goes.

use std::path::Path;

use rustal_wf::Event;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standing;
use rustal_wf::digest;

use crate::error::Error;
use crate::knowledge::address::Address;
use crate::workflow::store;

/// The open run with its record.
#[derive(Debug)]
pub(crate) struct Open {
    /// The run.
    pub(crate) run: Run,
    /// The phase it is at.
    pub(crate) phase: Phase,
    /// Its record.
    record: rustal_wf::Log,
}

impl Open {
    /// The run that is open in the app at `root`; none when no run is.
    ///
    /// # Errors
    ///
    /// What [`store::open`] returns.
    pub(crate) fn of(root: &Path) -> Result<Option<Self>, Error> {
        Ok(
            store::open(root)?.and_then(|(run, record)| match run.standing() {
                Standing::At(phase) => Some(Self { run, phase, record }),
                Standing::Completed | Standing::Abandoned => None,
            }),
        )
    }

    /// What happened since it began, the last time it did.
    pub(crate) fn events(&self) -> &[(String, Event)] {
        since(self.record.events())
    }

    /// What tells it from every other run, and from itself begun again.
    pub(crate) fn id(&self) -> String {
        let began = self.events().first().map_or("", |(at, _)| at.as_str());
        digest(&format!("{} {} {began}", self.run.name(), self.run.base()))
    }

    /// Adds `event` to its record.
    ///
    /// # Errors
    ///
    /// What [`store::add`] returns.
    pub(crate) fn add(&mut self, root: &Path, event: Event) -> Result<(), Error> {
        store::add(root, self.run.name(), &mut self.record, event)
    }
}

/// The `events` of a record since its run last began.
pub(crate) fn since(events: &[(String, Event)]) -> &[(String, Event)] {
    let from = events
        .iter()
        .rposition(|(_, event)| matches!(event, Event::Begun { .. }));
    events.get(from.unwrap_or_default()..).unwrap_or_default()
}

/// The addresses that were asked for in `events`: the scope a run declares.
pub(crate) fn asked(events: &[(String, Event)]) -> Vec<Address> {
    let mut out = Vec::new();
    for (_, event) in events {
        let Event::Read { asked, .. } = event else {
            continue;
        };
        for text in asked {
            if let Ok(address) = Address::parse(text)
                && !out.contains(&address)
            {
                out.push(address);
            }
        }
    }
    out
}
