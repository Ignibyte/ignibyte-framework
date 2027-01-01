//! What Kani proves of when a request may begin, and of what settles one whose answer was lost.

#[path = "../../platform/src/ledger/core.rs"]
pub mod core;

use self::core::Beside;
use self::core::Ended;
use self::core::Kept;
use self::core::Look;
use self::core::Next;
use self::core::Outcome;
use self::core::Programs;
use self::core::Said;
use self::core::Stage;

/// The most times that one request is handed on in a proof.
const TIMES: usize = 4;

/// Any of `all`.
fn any_of<T: Copy, const COUNT: usize>(all: [T; COUNT]) -> T {
    let at: usize = kani::any();
    kani::assume(at < COUNT);
    all[at]
}

/// Anything that may be kept of an id.
fn any_kept() -> Kept {
    any_of([Kept::Nothing, Kept::Running, Kept::Open, Kept::Closed])
}

/// A request begins exactly when its id is new and nothing else is open in its project. One whose
/// outcome is known is told again, for the same request alone, and an id is never another
/// request's. All else is refused, and what runs is told from what waits for a person.
#[kani::proof]
fn a_request_begins_once_and_alone() {
    let (kept, is_same) = (any_kept(), kani::any::<bool>());
    let beside = any_of([Beside::Nothing, Beside::Running, Beside::Open]);
    let next = core::next(kept, is_same, beside);
    let is_new = kept == Kept::Nothing;
    assert!(
        (next == Next::Begin) == (is_new && beside == Beside::Nothing),
        "a request begins beside what is open, or twice"
    );
    assert!(
        (next == Next::Repeat) == (kept == Kept::Closed && is_same),
        "an outcome is told again that is not known, or not of this request"
    );
    assert!(
        (next == Next::Taken) == (!is_new && !is_same),
        "an id is given to another request"
    );
    let runs = (is_new && beside == Beside::Running) || (is_same && kept == Kept::Running);
    assert!(
        (next == Next::Busy) == runs,
        "what runs is not told from what waits"
    );
}

/// An answer settles a request only when it is whole and no program of it was cut: one that is
/// not, one that left half a project, and a failure that names no program leave it open.
#[kani::proof]
fn an_answer_settles_only_what_ended() {
    let said = any_of([
        None,
        Some(Said::Done),
        Some(Said::Untouched),
        Some(Said::Failed),
        Some(Said::Half),
    ]);
    let programs = any_of([Programs::Unnamed, Programs::Ended, Programs::Cut]);
    let outcome = core::outcome(Ended { said, programs });
    let is_known = programs != Programs::Cut
        && match said {
            Some(Said::Done | Said::Untouched) => true,
            Some(Said::Failed) => programs == Programs::Ended,
            None | Some(Said::Half) => false,
        };
    assert!(
        (outcome != Outcome::Uncertain) == is_known,
        "an answer settles what nobody knows"
    );
    assert!(
        (outcome == Outcome::Done) == (is_known && said == Some(Said::Done)),
        "what was not done is called done"
    );
    assert!(
        (outcome == Outcome::NotDone) == (is_known && said == Some(Said::Untouched)),
        "what may have been written is called not done"
    );
}

/// A look settles nothing of a request for which a program was ever to be started.
#[kani::proof]
fn a_look_settles_nothing_that_was_started() {
    let (runs, started) = (kani::any::<bool>(), kani::any::<bool>());
    let look = core::look(runs, started);
    assert!(
        !started || look != Look::NotDone,
        "a request that was started is settled by a look"
    );
    assert!(
        (look == Look::Ask) == (started && !runs),
        "a person is asked too early, or not at all"
    );
}

/// However often one request is handed on, by whoever and whenever, it is carried out once at most,
/// and only by its own caller while that runs. It is assumed that a request that was taken is kept
/// as that before the next one asks, which the lock on the folder sees to.
#[kani::proof]
#[kani::unwind(6)]
fn a_handoff_is_taken_once() {
    let mut stage = any_of([Stage::Begun, Stage::Started, Stage::Taken, Stage::Over]);
    let mut done = 0_usize;
    for _ in 0..TIMES {
        let (is_same, runs) = (kani::any::<bool>(), kani::any::<bool>());
        if core::takes(is_same, runs, stage) {
            assert!(is_same && runs, "a request is taken by another");
            done += 1;
            stage = Stage::Taken;
        }
    }
    assert!(done <= 1, "a request is carried out twice");
}

/// A caller of `LAST` steps: it holds its file, gives it a name, keeps that it starts, starts its
/// program, and is over. It may end at any step, and a program that it started may go on.
const NAMED: u8 = 2;
const STARTED: u8 = 3;
const LAST: u8 = 5;

/// Whoever looks at a request, at any step of its caller and again at any later one, never finds
/// it not done when a program of it was or will be started. It is assumed that the file is held
/// before it has a name, which the live check of TICKET-195 sees.
#[kani::proof]
#[kani::unwind(4)]
fn nothing_is_settled_before_its_caller_ends() {
    // The last step that the caller comes to.
    let end: u8 = kani::any();
    kani::assume(end <= LAST);
    let mut step: u8 = 0;
    for _ in 0..2 {
        let later: u8 = kani::any();
        kani::assume(later >= step && later <= end);
        step = later;
        let has_ended = step == end && kani::any::<bool>();
        let program_runs = step > STARTED && step < LAST && kani::any::<bool>();
        if step < NAMED {
            continue;
        }
        let runs = !has_ended || program_runs;
        if core::look(runs, step >= STARTED) == Look::NotDone {
            assert!(
                has_ended && end < STARTED,
                "a request is settled as not done, and its caller starts it"
            );
        }
    }
}
