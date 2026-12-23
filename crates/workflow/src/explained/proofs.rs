//! What Kani proves of [`beside`], for every section of up to [`STATEMENTS`]
//! statements and every record of up to [`MOMENTS`] moments. The function treats
//! each statement and each moment alike, so the bounds are the proof's and not
//! the law's.

use super::Moment;
use super::beside;
use super::since;

/// The most statements a section has here.
const STATEMENTS: usize = 2;

/// The moments a record has here.
const MOMENTS: usize = 4;

/// Any record, with what each of its moments says and what the file then held.
fn any_record() -> ([[bool; STATEMENTS]; MOMENTS], [Option<u8>; MOMENTS]) {
    (kani::any(), kani::any())
}

/// The moments `says` and `bytes` tell.
fn told<'said>(
    says: &'said [[bool; STATEMENTS]; MOMENTS],
    bytes: &[Option<u8>; MOMENTS],
) -> [Moment<'said, u8>; MOMENTS] {
    std::array::from_fn(|at| Moment {
        says: &says[at],
        bytes: bytes[at],
    })
}

/// Once a section's words are of some bytes, nothing that happens later makes
/// them of others.
#[kani::proof]
#[kani::unwind(6)]
fn words_are_bound_once() {
    let (says, bytes) = any_record();
    let moments = told(&says, &bytes);
    let earlier = &moments[..MOMENTS - 1];
    if since(earlier).is_some() {
        assert!(
            beside(&moments) == beside(earlier),
            "old words explain newer bytes"
        );
    }
}

/// A section that says something for the first time now, and nothing unseen, is
/// of what the file holds now: an update made is an update taken.
#[kani::proof]
#[kani::unwind(6)]
fn new_words_are_of_the_present() {
    let (says, bytes) = any_record();
    let moments = told(&says, &bytes);
    let seen = |statement: usize, among: usize| (0..among).any(|at| says[at][statement]);
    let every = (0..STATEMENTS).all(|statement| seen(statement, MOMENTS));
    let new = (0..STATEMENTS).any(|statement| !seen(statement, MOMENTS - 1));
    if every && new {
        assert!(
            beside(&moments) == bytes.iter().rev().find_map(|held| *held),
            "new words explain older bytes"
        );
    }
}
