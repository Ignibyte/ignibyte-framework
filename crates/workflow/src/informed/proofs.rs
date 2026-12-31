//! What Kani proves of [`standpoint`](super::standpoint), for a record of any length.
//!
//! A record is read one instant at a time, by [`Regard::before`]. Each law starts from
//! what any part of a record may have told, not from its end, takes any one instant
//! more, and asks then. The first proof shows that such a start is sound where nothing
//! was read, and stays so with each instant; so what holds of one step holds of every
//! record. The last holds the function to reading a whole record in that order.
//!
//! What was read is kept beside it in a [`History`], which has the one return that
//! excuses the draft and knows nothing of how [`Regard`] works.

use super::First;
use super::Instant;
use super::Own;
use super::Question;
use super::Regard;
use super::Standpoint;

/// A passage that came back.
#[derive(Clone, Copy, PartialEq, Eq, kani::Arbitrary)]
struct Return {
    /// The sitting.
    sitting: u8,
    /// The passage.
    passage: u8,
    /// The version.
    version: u8,
}

/// What the instants read so far are, of one question.
#[derive(Clone, Copy, PartialEq, Eq, kani::Arbitrary)]
struct History {
    /// The sitting of the oldest appearance of the draft in its form.
    first: First<u8>,
    /// One return, older than that appearance, of the passage, as it is now, to that
    /// sitting: the three of one instant.
    witness: Option<Return>,
}

impl History {
    /// This with the next older instant, `one`.
    fn before(self, one: &Instant<u8>, asked: &Question<u8>) -> Self {
        match *one {
            Instant::Appeared {
                sitting,
                draft,
                form,
            } => {
                if draft == asked.draft && form == asked.form {
                    return Self {
                        first: sitting.map_or(First::Nobody, First::By),
                        witness: None,
                    };
                }
            }
            Instant::Returned {
                sitting,
                passage,
                version,
            } => {
                let one = Return {
                    sitting,
                    passage,
                    version,
                };
                if excuses(one, self.first, asked) {
                    return Self {
                        witness: Some(one),
                        ..self
                    };
                }
            }
        }
        self
    }
}

/// Whether the one return `one` is of the passage, as it is now, to the sitting of the
/// first appearance `first`.
fn excuses(one: Return, first: First<u8>, asked: &Question<u8>) -> bool {
    first == First::By(one.sitting) && one.passage == asked.passage && one.version == asked.version
}

/// Any instant.
fn any_instant() -> Instant<u8> {
    if kani::any() {
        Instant::Returned {
            sitting: kani::any(),
            passage: kani::any(),
            version: kani::any(),
        }
    } else {
        Instant::Appeared {
            sitting: kani::any(),
            draft: kani::any(),
            form: kani::any(),
        }
    }
}

/// Any question.
fn any_question() -> Question<u8> {
    Question {
        draft: kani::any(),
        form: kani::any(),
        passage: kani::any(),
        version: kani::any(),
    }
}

/// Whether `regard` tells what `history` is.
fn is_sound(regard: Regard<u8>, history: History, asked: &Question<u8>) -> bool {
    regard.first == history.first
        && (regard.own == Own::Present) == history.witness.is_some()
        && history
            .witness
            .is_none_or(|one| excuses(one, history.first, asked))
}

/// What any part of a record may have told, with what it was, and one instant more.
fn any_step(asked: &Question<u8>) -> (Regard<u8>, History) {
    let own = match kani::any() {
        0_u8 => Own::Nothing,
        1 => Own::Other,
        _ => Own::Present,
    };
    let regard = Regard {
        first: kani::any(),
        own,
        earlier: kani::any(),
        later: kani::any(),
    };
    let history: History = kani::any();
    kani::assume(is_sound(regard, history, asked));
    let one = any_instant();
    (regard.before(&one, asked), history.before(&one, asked))
}

/// What is told of a record is sound where nothing was read, and with each instant.
#[kani::proof]
fn a_record_tells_what_happened() {
    let asked = any_question();
    let none = History {
        first: First::Unmet,
        witness: None,
    };
    assert!(
        is_sound(Regard::NONE, none, &asked),
        "an empty record tells something"
    );
    let (regard, history) = any_step(&asked);
    assert!(
        is_sound(regard, history, &asked),
        "an instant more, and what is told is not what happened"
    );
}

/// A draft that stands was first seen in one sitting, and one return, of the passage and
/// of the version there is now, had come to that sitting before.
#[kani::proof]
fn a_decision_that_stands_followed_its_return() {
    let asked = any_question();
    let (regard, history) = any_step(&asked);
    if regard.standpoint() == Standpoint::Stands {
        assert!(
            matches!(history.first, First::By(_)),
            "a draft of no sitting stands"
        );
        assert!(
            history
                .witness
                .is_some_and(|one| excuses(one, history.first, &asked)),
            "a draft stands on what had not come back to its sitting"
        );
    }
}

/// A draft that stands on a passage stands on the version there is now.
#[kani::proof]
fn a_decision_that_stands_is_of_the_present() {
    let asked = any_question();
    let (regard, history) = any_step(&asked);
    if regard.standpoint() == Standpoint::Stands {
        assert!(
            history
                .witness
                .is_some_and(|one| one.version == asked.version),
            "a draft stands on a version that never came back to it"
        );
    }
}

/// When no return of the passage as it is now had come to the draft's sitting before
/// the draft, it does not stand, whatever came back in other bytes, elsewhere or after
/// it.
#[kani::proof]
fn an_older_reading_excuses_nothing() {
    let asked = any_question();
    let (regard, history) = any_step(&asked);
    if history.witness.is_none() {
        assert!(
            regard.standpoint() != Standpoint::Stands,
            "an older reading, or a later one, excuses a draft"
        );
    }
}

/// The function reads a whole record so, from its newest instant to its oldest: for any
/// record of three, a draft stands when, and only when, one return excuses it that is
/// older than each of its appearances.
#[kani::proof]
#[kani::unwind(5)]
fn a_record_is_read_to_its_oldest_instant() {
    let record: [Instant<u8>; 3] = [any_instant(), any_instant(), any_instant()];
    let asked = any_question();
    let mut excused = false;
    let mut returned = [None; 3];
    let mut at = 0;
    while at < record.len() {
        match record[at] {
            Instant::Returned {
                sitting,
                passage,
                version,
            } => {
                returned[at] = Some(Return {
                    sitting,
                    passage,
                    version,
                });
            }
            Instant::Appeared {
                sitting,
                draft,
                form,
            } => {
                if draft == asked.draft && form == asked.form {
                    let first = sitting.map_or(First::Nobody, First::By);
                    let mut earlier = 0;
                    while earlier < at {
                        excused |= returned[earlier].is_some_and(|one| excuses(one, first, &asked));
                        earlier += 1;
                    }
                    break;
                }
            }
        }
        at += 1;
    }
    let stands = super::standpoint(
        &record,
        asked.draft,
        asked.form,
        asked.passage,
        asked.version,
    ) == Standpoint::Stands;
    assert!(
        stands == excused,
        "a whole record is not read from its newest instant"
    );
}
