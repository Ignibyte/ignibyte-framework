//! Why a record is refused.

use std::fmt;

use crate::phase::Phase;

/// The law an event breaks, or what is wrong with a record's line.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Broken {
    /// The record's first event is not a beginning.
    NotBegun,
    /// A run begins while the one before it is open or completed.
    AlreadyBegun,
    /// An event follows the run's end.
    Ended,
    /// An event is of a phase the run is not at.
    OutOfOrder {
        /// The phase of the event.
        given: Phase,
        /// The phase the run is at.
        at: Phase,
    },
    /// A phase passes on another tree than the one code passed on.
    OtherTree(Phase),
    /// A phase passes on another promise than the one planned.
    OtherPromise(Phase),
    /// The run goes back to a phase that is not an earlier one that writes.
    NoWayBack(Phase),
    /// A review's request is not named for its place and for what it is of.
    OtherRequest,
    /// A decision is of no request that is open.
    Undecidable,
    /// A decision does not say who made it, or why.
    Unsaid,
    /// A line is not what the engine wrote there.
    Line(usize),
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotBegun => f.write_str("the run has not begun"),
            Self::AlreadyBegun => f.write_str("the run has begun, and was not abandoned"),
            Self::Ended => f.write_str("the run has ended"),
            Self::OutOfOrder { given, at } => {
                write!(f, "`{given}` is out of order: the run is at `{at}`")
            }
            Self::OtherTree(phase) => write!(
                f,
                "`{phase}` is of another tree than the one `code` passed on"
            ),
            Self::OtherPromise(phase) => {
                write!(f, "`{phase}` is of another promise than the one planned")
            }
            Self::NoWayBack(phase) => write!(
                f,
                "a run goes back to `plan` or `code`, from a later phase, and not to `{phase}`"
            ),
            Self::OtherRequest => f.write_str(
                "a request for a review is not named for its place and for what it is of",
            ),
            Self::Undecidable => f.write_str(
                "a decision is of the last request alone, and once: this one is of another, or a \
                 second",
            ),
            Self::Unsaid => f.write_str("a decision says who made it and why, each in words"),
            Self::Line(line) => write!(
                f,
                "line {line} is not what the engine wrote there: it was edited, moved, or the \
                 one before it was taken out"
            ),
        }
    }
}

impl std::error::Error for Broken {}
