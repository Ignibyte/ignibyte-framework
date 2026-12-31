//! What Kani proves of [`inspection`](super::inspection), for reviews of any length.
//!
//! The steps are read one at a time by [`after`]. Each law starts from any last request,
//! so from what any part of a record may have left, and takes any one step more.

use super::Inspection;
use super::Last;
use super::Sight;
use super::Step;

/// An acceptance stands for the run, the attempt, the tree, the promise and the pages it
/// was asked of, and for no other: one of them different, and it does not stand.
#[kani::proof]
fn an_acceptance_stands_for_what_it_saw_alone() {
    let last: Option<Last<u8>> = kani::any();
    let step: Step<u8> = kani::any();
    let now: Sight<u8> = kani::any();
    let last = super::after(last, &step);
    if super::stands(last.as_ref(), &now) == Inspection::Accepted {
        assert!(
            last.is_some_and(|last| last.sight.run == now.run
                && last.sight.base == now.base
                && last.sight.attempt == now.attempt
                && last.sight.tree == now.tree
                && last.sight.promise == now.promise
                && last.sight.pages == now.pages
                && last.decided == Some(true)),
            "an acceptance stands for what nobody looked at"
        );
    }
}

/// Once a review is asked for, nothing stands until that request itself is decided: an
/// acceptance of an earlier one, or one that comes late, accepts nothing.
#[kani::proof]
fn a_later_request_ends_an_earlier_one() {
    let last: Option<Last<u8>> = kani::any();
    let request: u8 = kani::any();
    let sight: Sight<u8> = kani::any();
    let asked = super::after(last, &Step::Asked { request, sight });
    let now: Sight<u8> = kani::any();
    assert!(
        super::stands(asked.as_ref(), &now) != Inspection::Accepted,
        "a request is accepted as it is made"
    );
    let other: u8 = kani::any();
    kani::assume(other != request);
    let late = Step::Decided {
        request: other,
        is_accepted: kani::any(),
    };
    assert!(
        super::stands(super::after(asked, &late).as_ref(), &now) != Inspection::Accepted,
        "a decision on an earlier request accepts a later one"
    );
}

/// The first decision on a request is the one that counts.
#[kani::proof]
fn a_request_is_decided_once() {
    let last: Last<u8> = kani::any();
    kani::assume(last.decided.is_some());
    let step = Step::Decided {
        request: kani::any(),
        is_accepted: kani::any(),
    };
    assert!(
        super::after(Some(last), &step) == Some(last),
        "a second decision takes the place of the first"
    );
}
