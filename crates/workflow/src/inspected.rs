//! Whether a review's decision stands.
//!
//! A review is asked of exactly what there is to look at: one attempt of one run, and the
//! digests of the tree, the promise and the pages a reader reads. A decision is of one
//! request. It stands while what there is now is what was asked of, and no later request
//! was made. A reopening begins another attempt, so it ends every decision before it,
//! though the bytes come back the same.
//!
//! No phase is a decision, and a decision passes no phase.

#[cfg(kani)]
mod proofs;

use serde::Deserialize;
use serde::Serialize;

/// What a review looks at.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[serde(deny_unknown_fields)]
pub struct Sight<T> {
    /// The run, by its name.
    pub run: T,
    /// The commit it began from.
    pub base: T,
    /// The attempt, as [`Log::attempt`](crate::Log::attempt) counts it.
    pub attempt: T,
    /// The digest of the tree code passed on.
    pub tree: T,
    /// The hash of what was planned.
    pub promise: T,
    /// The digest of the pages of `docs/` and the prose beside them.
    pub pages: T,
}

impl Sight<String> {
    /// This, borrowed.
    #[must_use]
    pub fn borrowed(&self) -> Sight<&str> {
        Sight {
            run: &self.run,
            base: &self.base,
            attempt: &self.attempt,
            tree: &self.tree,
            promise: &self.promise,
            pages: &self.pages,
        }
    }
}

/// One step of a run's reviews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Step<T> {
    /// A review was asked for.
    Asked {
        /// The request's name.
        request: T,
        /// What it is of.
        sight: Sight<T>,
    },
    /// A request was decided.
    Decided {
        /// The request's name.
        request: T,
        /// Whether what was looked at is accepted.
        is_accepted: bool,
    },
}

/// How what there is now stands to a run's reviews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inspection {
    /// No review was asked for.
    Unasked,
    /// The last request is of something else than what there is now.
    Stale,
    /// The last request is of what there is now, and nobody decided it.
    Waiting,
    /// It was refused.
    Refused,
    /// It was accepted.
    Accepted,
}

/// The last request, and what was decided of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
struct Last<T> {
    /// The request's name.
    request: T,
    /// What it is of.
    sight: Sight<T>,
    /// Whether it was accepted; none while nobody decided.
    decided: Option<bool>,
}

/// The last request as `step` leaves it. A decision on another request, or a second one,
/// changes nothing.
fn after<T: Copy + PartialEq>(last: Option<Last<T>>, step: &Step<T>) -> Option<Last<T>> {
    match *step {
        Step::Asked { request, sight } => Some(Last {
            request,
            sight,
            decided: None,
        }),
        Step::Decided {
            request,
            is_accepted,
        } => last.map(|last| Last {
            decided: if last.request == request {
                last.decided.or(Some(is_accepted))
            } else {
                last.decided
            },
            ..last
        }),
    }
}

/// How `now` stands to the last request.
fn stands<T: PartialEq>(last: Option<&Last<T>>, now: &Sight<T>) -> Inspection {
    match last {
        None => Inspection::Unasked,
        Some(last) if last.sight != *now => Inspection::Stale,
        Some(Last { decided: None, .. }) => Inspection::Waiting,
        Some(Last {
            decided: Some(false),
            ..
        }) => Inspection::Refused,
        Some(Last {
            decided: Some(true),
            ..
        }) => Inspection::Accepted,
    }
}

/// How what there is `now` stands to the reviews of its run, `steps`, the oldest first.
#[must_use]
pub fn inspection<T: Copy + PartialEq>(steps: &[Step<T>], now: &Sight<T>) -> Inspection {
    stands(steps.iter().fold(None, after).as_ref(), now)
}
