//! A run as its events leave it, and the laws each event keeps:
//!
//! 1. A run begins once. An abandoned one may begin again, from nothing.
//! 2. A phase passes only when the run is at it, so none is skipped.
//! 3. Code and every phase after it pass on the promise that was planned.
//! 4. Test, document and complete pass on the tree code passed on.
//! 5. Going back to a phase voids its pass and each later one.
//! 6. Nothing follows the end.

#[cfg(kani)]
mod proofs;

use crate::broken::Broken;
use crate::event::Event;
use crate::phase::Phase;

/// Where a run stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// At a phase, which has not passed.
    At(Phase),
    /// Every phase passed.
    Completed,
    /// It ended unfinished.
    Abandoned,
}

/// A run, after some events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Its name.
    name: String,
    /// The commit it began from.
    base: String,
    /// Where it stands.
    standing: Standing,
    /// What was planned; none until plan passes, and after it is reopened.
    promise: Option<String>,
    /// The tree code passed on; none until it does, and after it is
    /// reopened.
    tree: Option<String>,
    /// Whether plan has ever passed.
    planned: bool,
}

impl Run {
    /// The run `before` as `event` leaves it.
    ///
    /// # Errors
    ///
    /// The [`Broken`] law, when the event may not follow.
    pub fn after(before: Option<Self>, event: &Event) -> Result<Self, Broken> {
        let begins = before
            .as_ref()
            .is_none_or(|run| run.standing == Standing::Abandoned);
        if let Event::Begun { run, base } = event {
            return if begins {
                Ok(Self {
                    name: run.clone(),
                    base: base.clone(),
                    standing: Standing::At(Phase::Plan),
                    promise: None,
                    tree: None,
                    planned: false,
                })
            } else {
                Err(Broken::AlreadyBegun)
            };
        }
        let mut run = before.ok_or(Broken::NotBegun)?;
        let Standing::At(at) = run.standing else {
            return Err(Broken::Ended);
        };
        match event {
            Event::Passed {
                phase,
                tree,
                promise,
                ..
            } => run.pass(at, *phase, tree, promise)?,
            Event::Held { phase, .. } if *phase != at => {
                return Err(Broken::OutOfOrder { given: *phase, at });
            }
            Event::Reopened { phase, .. } => run.reopen(at, *phase)?,
            Event::Abandoned { .. } => run.standing = Standing::Abandoned,
            Event::Held { .. }
            | Event::Noted { .. }
            | Event::Explained { .. }
            | Event::Read { .. }
            | Event::Returned { .. }
            | Event::Decided { .. }
            | Event::Begun { .. } => {}
        }
        Ok(run)
    }

    /// Passes `phase` of a run that is at `at`, on `tree` and `promise`.
    fn pass(&mut self, at: Phase, phase: Phase, tree: &str, promise: &str) -> Result<(), Broken> {
        if phase != at {
            return Err(Broken::OutOfOrder { given: phase, at });
        }
        if phase == Phase::Plan {
            self.promise = Some(promise.to_owned());
            self.planned = true;
        } else if self.promise.as_deref() != Some(promise) {
            return Err(Broken::OtherPromise(phase));
        }
        if phase == Phase::Code {
            self.tree = Some(tree.to_owned());
        } else if phase > Phase::Code && self.tree.as_deref() != Some(tree) {
            return Err(Broken::OtherTree(phase));
        }
        self.standing = phase.next().map_or(Standing::Completed, Standing::At);
        Ok(())
    }

    /// Takes a run that is at `at` back to `phase`.
    fn reopen(&mut self, at: Phase, phase: Phase) -> Result<(), Broken> {
        if phase > Phase::Code || phase >= at {
            return Err(Broken::NoWayBack(phase));
        }
        self.tree = None;
        if phase == Phase::Plan {
            self.promise = None;
        }
        self.standing = Standing::At(phase);
        Ok(())
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The commit it began from.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Where it stands.
    #[must_use]
    pub const fn standing(&self) -> Standing {
        self.standing
    }

    /// The hash of what was planned; none while that is open.
    #[must_use]
    pub fn promise(&self) -> Option<&str> {
        self.promise.as_deref()
    }

    /// The tree code passed on; none while that is open.
    #[must_use]
    pub fn tree(&self) -> Option<&str> {
        self.tree.as_deref()
    }

    /// Whether plan has ever passed: code may be there from then on, even
    /// when plan is open again.
    #[must_use]
    pub const fn planned(&self) -> bool {
        self.planned
    }
}
