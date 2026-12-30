//! Whether a decision followed what it cites.
//!
//! A passage of the app comes back to a sitting, one agent of one session until its
//! context is cut, in a version. A draft, a decision or a scenario, takes a form in
//! a sitting. A draft rests on a passage when the version there is now had come back
//! to the sitting its form first appeared in, before it appeared. Each moment is an
//! event of a run's record: [`Event::Returned`](crate::Event::Returned) and
//! [`Event::Decided`](crate::Event::Decided).

#[cfg(kani)]
mod proofs;

/// One thing a run's record tells, as it bears on what a draft rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instant<T> {
    /// A passage came back whole.
    Returned {
        /// The sitting it came back to.
        sitting: T,
        /// The passage.
        passage: T,
        /// What it said: its digest.
        version: T,
    },
    /// A draft was seen in a form.
    Appeared {
        /// The sitting whose call wrote it; none when no one sitting's did.
        sitting: Option<T>,
        /// The draft.
        draft: T,
        /// The form.
        form: T,
    },
}

/// How a draft stands to a passage it rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standpoint {
    /// It followed the passage as it is now.
    Stands,
    /// The passage never came back to its sitting.
    Unreturned,
    /// The passage came back after it.
    Late,
    /// The passage came back before it in another version alone.
    Stale,
    /// No one sitting wrote it.
    Outside,
}

/// What is asked of a record: how one draft, in one form, stands to one passage in the
/// version there is now.
#[derive(Clone, Copy, Debug)]
struct Question<T> {
    /// The draft.
    draft: T,
    /// Its form.
    form: T,
    /// The passage.
    passage: T,
    /// What it says now.
    version: T,
}

/// Who wrote a draft in the form it is asked of, where it first had it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
enum First<T> {
    /// It was not met in that form.
    Unmet,
    /// No one sitting.
    Nobody,
    /// This sitting.
    By(T),
}

/// What came back to the sitting a draft first appeared in, before it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Own {
    /// Nothing of the passage.
    Nothing,
    /// The passage in other versions alone.
    Other,
    /// The passage as it is now.
    Present,
}

/// What a record tells of a question, read from its newest instant back to its
/// oldest. So the last appearance met is the first there was, and what is met after
/// it came before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Regard<T> {
    /// Whose the oldest appearance met is.
    first: First<T>,
    /// What came back to that sitting before it.
    own: Own,
    /// Whether the passage came back to anyone before it, as it is now; with no
    /// appearance met, whether it came back at all.
    earlier: bool,
    /// Whether it came back to anyone after it, as it is now.
    later: bool,
}

impl<T: Copy + PartialEq> Regard<T> {
    /// What no instant tells.
    const NONE: Self = Self {
        first: First::Unmet,
        own: Own::Nothing,
        earlier: false,
        later: false,
    };

    /// This with the next older instant, `one`.
    fn before(self, one: &Instant<T>, asked: &Question<T>) -> Self {
        match one {
            Instant::Appeared {
                sitting,
                draft,
                form,
            } if *draft == asked.draft && *form == asked.form => Self {
                first: sitting.map_or(First::Nobody, First::By),
                own: Own::Nothing,
                earlier: false,
                later: self.later || self.earlier,
            },
            Instant::Returned {
                sitting,
                passage,
                version,
            } if *passage == asked.passage => {
                let is_now = *version == asked.version;
                let is_own = self.first == First::By(*sitting);
                Self {
                    own: match self.own {
                        Own::Nothing | Own::Other if is_own && is_now => Own::Present,
                        Own::Nothing if is_own => Own::Other,
                        own => own,
                    },
                    earlier: self.earlier || is_now,
                    ..self
                }
            }
            Instant::Appeared { .. } | Instant::Returned { .. } => self,
        }
    }

    /// How the draft stands.
    fn standpoint(self) -> Standpoint {
        let is_of_one = matches!(self.first, First::By(_));
        match self.own {
            Own::Present => Standpoint::Stands,
            Own::Other => Standpoint::Stale,
            Own::Nothing if self.earlier && !is_of_one => Standpoint::Outside,
            Own::Nothing if self.later => Standpoint::Late,
            Own::Nothing => Standpoint::Unreturned,
        }
    }
}

/// How the draft `draft`, in the form `form`, stands to `passage`, which now says
/// `version`, by `instants`, the oldest first.
#[must_use]
pub fn standpoint<T: Copy + PartialEq>(
    instants: &[Instant<T>],
    draft: T,
    form: T,
    passage: T,
    version: T,
) -> Standpoint {
    let asked = Question {
        draft,
        form,
        passage,
        version,
    };
    let instants = instants.iter().rev();
    instants
        .fold(Regard::NONE, |regard, one| regard.before(one, &asked))
        .standpoint()
}
