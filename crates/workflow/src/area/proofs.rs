//! What Kani proves of [`Area`], for each area at each phase.

use super::Area;
use crate::phase::Phase;

/// What code passed on is what every later phase is held to, so no later
/// phase may write it.
#[kani::proof]
fn nothing_counted_is_written_after_code() {
    let area: Area = kani::any();
    let phase: Phase = kani::any();
    if area.counted() && phase > Phase::Code {
        assert!(
            !area.written_at(phase),
            "a counted file may be written after code passed"
        );
    }
}

/// A record is the engine's alone to write.
#[kani::proof]
fn no_phase_writes_a_record() {
    let phase: Phase = kani::any();
    assert!(
        !Area::Record.written_at(phase),
        "a phase may write a run's record"
    );
}

/// The app and its rulers are written at code, and at no other phase.
#[kani::proof]
fn the_app_is_written_at_code_alone() {
    let area = if kani::any() { Area::App } else { Area::Ruler };
    let phase: Phase = kani::any();
    assert!(
        area.written_at(phase) == (phase == Phase::Code),
        "the app is written out of code, or not in it"
    );
}

/// A promise is written before anything is built on it, and not after.
#[kani::proof]
fn a_promise_is_written_at_plan_alone() {
    let phase: Phase = kani::any();
    assert!(
        Area::Promise.written_at(phase) == (phase == Phase::Plan),
        "a promise is written out of plan, or not in it"
    );
}
