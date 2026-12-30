//! What Kani proves of [`Run`], for a record of any length.
//!
//! Each proof of a step starts from any sound run, not from a beginning, and
//! the first shows that a step leaves a sound run sound. So what holds of one
//! step holds of every record the laws accept.
//!
//! What a run passed is kept beside it in a [`History`], which reads the
//! events alone and knows nothing of how [`Run`] works. The laws compare
//! hashes for equality and do nothing else with them, so three that differ
//! stand for any.

use super::Run;
use super::Standing;
use crate::event::Event;
use crate::phase::Phase;

/// One of three hashes.
#[derive(Clone, Copy, PartialEq, Eq, kani::Arbitrary)]
enum Hash {
    /// The first.
    A,
    /// The second.
    B,
    /// The third.
    C,
}

impl Hash {
    /// The hash as an event has it.
    fn text(self) -> String {
        self.name().to_owned()
    }

    /// Its text.
    const fn name(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::C => "c",
        }
    }
}

/// What a phase passed on.
#[derive(Clone, Copy, PartialEq, Eq, kani::Arbitrary)]
struct Pass {
    /// The app's tree.
    tree: Hash,
    /// What was promised.
    promise: Hash,
}

/// The pass of each phase that stands: none when it has not passed, or was
/// gone back on.
#[derive(Clone, Copy, PartialEq, Eq, kani::Arbitrary)]
struct History {
    /// Plan's.
    plan: Option<Pass>,
    /// Code's.
    code: Option<Pass>,
    /// Test's.
    test: Option<Pass>,
    /// Document's.
    document: Option<Pass>,
    /// Complete's.
    complete: Option<Pass>,
}

impl History {
    /// A run's when it begins.
    const NONE: Self = Self {
        plan: None,
        code: None,
        test: None,
        document: None,
        complete: None,
    };

    /// The pass of `phase`.
    const fn of(&self, phase: Phase) -> Option<Pass> {
        match phase {
            Phase::Plan => self.plan,
            Phase::Code => self.code,
            Phase::Test => self.test,
            Phase::Document => self.document,
            Phase::Complete => self.complete,
        }
    }

    /// This history after `step`.
    fn after(mut self, step: Step) -> Self {
        match step {
            Step::Begun => return Self::NONE,
            Step::Passed(phase, pass) => match phase {
                Phase::Plan => self.plan = Some(pass),
                Phase::Code => self.code = Some(pass),
                Phase::Test => self.test = Some(pass),
                Phase::Document => self.document = Some(pass),
                Phase::Complete => self.complete = Some(pass),
            },
            Step::Reopened(phase) => {
                if phase <= Phase::Plan {
                    self.plan = None;
                }
                if phase <= Phase::Code {
                    self.code = None;
                }
                if phase <= Phase::Test {
                    self.test = None;
                }
                if phase <= Phase::Document {
                    self.document = None;
                }
                self.complete = None;
            }
            Step::Held(_)
            | Step::Noted
            | Step::Explained
            | Step::Read
            | Step::Returned
            | Step::Decided
            | Step::Abandoned => {}
        }
        self
    }

    /// Whether every phase passed, each on the promise that was planned, and
    /// each after code on the tree code passed on.
    fn whole(&self) -> bool {
        let Self {
            plan: Some(plan),
            code: Some(code),
            test: Some(test),
            document: Some(document),
            complete: Some(complete),
        } = self
        else {
            return false;
        };
        [code, test, document, complete]
            .iter()
            .all(|pass| pass.promise == plan.promise)
            && [test, document, complete]
                .iter()
                .all(|pass| pass.tree == code.tree)
    }
}

/// An event, less the words the laws do not read.
#[derive(Clone, Copy, PartialEq, Eq, kani::Arbitrary)]
enum Step {
    /// [`Event::Begun`].
    Begun,
    /// [`Event::Passed`].
    Passed(Phase, Pass),
    /// [`Event::Held`].
    Held(Phase),
    /// [`Event::Reopened`].
    Reopened(Phase),
    /// [`Event::Noted`].
    Noted,
    /// [`Event::Explained`].
    Explained,
    /// [`Event::Read`].
    Read,
    /// [`Event::Returned`].
    Returned,
    /// [`Event::Decided`].
    Decided,
    /// [`Event::Abandoned`].
    Abandoned,
}

impl Step {
    /// The event it stands for.
    fn event(self) -> Event {
        match self {
            Self::Begun => Event::Begun {
                run: String::new(),
                base: String::new(),
            },
            Self::Passed(phase, pass) => Event::Passed {
                phase,
                tree: pass.tree.text(),
                promise: pass.promise.text(),
                proofs: Vec::new(),
            },
            Self::Held(phase) => Event::Held {
                phase,
                reasons: Vec::new(),
            },
            Self::Reopened(phase) => Event::Reopened {
                phase,
                because: String::new(),
            },
            Self::Noted => Event::Noted {
                note: String::new(),
            },
            Self::Explained => Event::Explained {
                says: Vec::new(),
                files: Vec::new(),
            },
            Self::Read => Event::Read {
                asked: Vec::new(),
                passages: Vec::new(),
            },
            Self::Returned => Event::Returned {
                reading: String::new(),
                sitting: String::new(),
                calls: Vec::new(),
                passages: Vec::new(),
            },
            Self::Decided => Event::Decided {
                sitting: None,
                drafts: Vec::new(),
            },
            Self::Abandoned => Event::Abandoned {
                because: String::new(),
            },
        }
    }
}

/// Every event has its [`Step`]: a new one does not compile until it has.
const fn told(event: &Event) {
    match event {
        Event::Begun { .. }
        | Event::Passed { .. }
        | Event::Held { .. }
        | Event::Reopened { .. }
        | Event::Noted { .. }
        | Event::Explained { .. }
        | Event::Read { .. }
        | Event::Returned { .. }
        | Event::Decided { .. }
        | Event::Abandoned { .. } => {}
    }
}

/// Whether the phases that stand in `history` are those before `at` and no
/// other, each on one promise, and each after code on code's tree.
fn passed_up_to(history: &History, at: Option<Phase>) -> bool {
    let mut phase = Some(Phase::Plan);
    while let Some(one) = phase {
        let before = at.is_none_or(|at| one < at);
        let Some(pass) = history.of(one) else {
            if before {
                return false;
            }
            phase = one.next();
            continue;
        };
        let promised = history
            .plan
            .is_some_and(|plan| plan.promise == pass.promise);
        let built = one <= Phase::Code || history.code.is_some_and(|code| code.tree == pass.tree);
        if !before || !promised || !built {
            return false;
        }
        phase = one.next();
    }
    true
}

/// Whether `run` is what `history` leaves, at the phase its passes lead to.
fn sound(run: &Run, history: &History, at: Option<Phase>) -> bool {
    let stands = match run.standing {
        Standing::At(phase) => at == Some(phase),
        Standing::Completed => at.is_none(),
        Standing::Abandoned => at.is_some(),
    };
    stands
        && passed_up_to(history, at)
        && run.promise.as_deref() == history.plan.map(|pass| pass.promise.name())
        && run.tree.as_deref() == history.code.map(|pass| pass.tree.name())
        && (run.planned || history.plan.is_none())
}

/// The phase `history` leads to: the first with no pass, or none.
fn place(history: &History) -> Option<Phase> {
    let mut phase = Some(Phase::Plan);
    while let Some(one) = phase {
        if history.of(one).is_none() {
            return Some(one);
        }
        phase = one.next();
    }
    None
}

/// Any sound run, with its history.
fn any_sound() -> (Run, History) {
    let history: History = kani::any();
    let at = place(&history);
    kani::assume(passed_up_to(&history, at));
    let standing = match at {
        None => Standing::Completed,
        Some(_) if kani::any() => Standing::Abandoned,
        Some(phase) => Standing::At(phase),
    };
    let run = Run {
        name: String::new(),
        base: String::new(),
        standing,
        promise: history.plan.map(|pass| pass.promise.text()),
        tree: history.code.map(|pass| pass.tree.text()),
        planned: history.plan.is_some() || kani::any(),
    };
    (run, history)
}

/// A run begins sound, from nothing and by beginning alone.
#[kani::proof]
#[kani::unwind(7)]
fn a_run_begins_once() {
    let step: Step = kani::any();
    match Run::after(None, &step.event()) {
        Ok(run) => {
            assert!(step == Step::Begun, "a record starts with no beginning");
            assert!(
                sound(&run, &History::NONE, Some(Phase::Plan)),
                "a run begins past its start"
            );
        }
        Err(_) => assert!(step != Step::Begun, "a run may not begin"),
    }
}

/// A completed run passed every phase, each on the promise that was planned,
/// and each after code on the tree code passed on.
#[kani::proof]
#[kani::unwind(7)]
fn a_completed_run_passed_every_phase() {
    let (run, history) = any_sound();
    let step: Step = kani::any();
    let event = step.event();
    told(&event);
    if let Ok(after) = Run::after(Some(run), &event) {
        let history = history.after(step);
        assert!(
            sound(&after, &history, place(&history)),
            "a run is not what its events leave"
        );
        if after.standing == Standing::Completed {
            assert!(history.whole(), "a run completed with a phase unpassed");
        }
    }
}

/// A run goes on by one phase, and only as that phase passes.
#[kani::proof]
#[kani::unwind(7)]
fn no_phase_is_skipped() {
    let (run, _) = any_sound();
    let step: Step = kani::any();
    let before = run.standing;
    if let (Standing::At(at), Ok(after)) = (before, Run::after(Some(run), &step.event())) {
        let next = at.next().map_or(Standing::Completed, Standing::At);
        match step {
            Step::Passed(phase, _) => {
                assert!(phase == at, "a phase passed out of its turn");
                assert!(after.standing == next, "a pass led elsewhere");
            }
            Step::Reopened(phase) => {
                assert!(phase < at, "a run went forward by going back");
                assert!(
                    after.standing == Standing::At(phase),
                    "a run went elsewhere"
                );
            }
            Step::Abandoned => assert!(
                after.standing == Standing::Abandoned,
                "an abandoned run goes on"
            ),
            Step::Held(_)
            | Step::Noted
            | Step::Explained
            | Step::Read
            | Step::Returned
            | Step::Decided => {
                assert!(after.standing == before, "a run moved with no pass");
            }
            Step::Begun => assert!(false, "a run began while it was open"),
        }
    }
}

/// Nothing follows the end, but an abandoned run may begin again.
#[kani::proof]
#[kani::unwind(7)]
fn nothing_follows_the_end() {
    let (run, _) = any_sound();
    let step: Step = kani::any();
    let before = run.standing;
    kani::assume(!matches!(before, Standing::At(_)));
    let again = before == Standing::Abandoned && step == Step::Begun;
    assert!(
        Run::after(Some(run), &step.event()).is_ok() == again,
        "an event followed the end, or an abandoned run may not begin again"
    );
}

/// The laws refuse no more than they say: a phase in its turn, on the
/// promise and the tree it is held to, passes.
#[kani::proof]
#[kani::unwind(7)]
fn a_phase_in_its_turn_passes() {
    let (run, history) = any_sound();
    let pass: Pass = kani::any();
    let Standing::At(at) = run.standing else {
        return;
    };
    let promised = at == Phase::Plan
        || history
            .plan
            .is_some_and(|plan| plan.promise == pass.promise);
    let built = at <= Phase::Code || history.code.is_some_and(|code| code.tree == pass.tree);
    let passed = Run::after(Some(run), &Step::Passed(at, pass).event()).is_ok();
    assert!(
        passed == (promised && built),
        "a phase was refused in its turn, or passed on another promise or tree"
    );
}
