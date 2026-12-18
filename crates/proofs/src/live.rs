//! What Kani proves of which live parts of a page are asked for again.

#[path = "../../recipes/recipes/block/templates/live_core.rs"]
pub mod core;

/// The most topics a page is proved with, and the most a part reads.
const TOPICS: usize = 3;

/// A part is asked for again exactly when a topic it reads has a version now
/// that the page did not have, and never when the page has the versions now:
/// so a write is never missed, a part no write touched is not asked for, and
/// once the page has the new versions the same versions ask for nothing, which
/// is how a stream that drops and returns shows nothing twice. It is proved of
/// any versions of up to three topics and any part that reads up to three of
/// them, a place past the end included.
#[kani::proof]
#[kani::unwind(5)]
fn the_parts_asked_for_again_are_those_changed() {
    let had: [u64; TOPICS] = kani::any();
    let now: [u64; TOPICS] = kani::any();
    let (had_len, now_len, reads_len): (usize, usize, usize) =
        (kani::any(), kani::any(), kani::any());
    kani::assume(had_len <= TOPICS && now_len <= TOPICS && reads_len <= TOPICS);
    let reads: [usize; TOPICS] = kani::any();
    kani::assume(reads.iter().all(|place| *place <= TOPICS));
    let (Some(had), Some(now), Some(reads)) = (
        had.get(..had_len),
        now.get(..now_len),
        reads.get(..reads_len),
    ) else {
        return;
    };
    let changed = reads.iter().any(|place| had.get(*place) != now.get(*place));
    assert!(
        core::is_asked(reads, had, now) == changed,
        "a part is asked for again unlike its versions"
    );
    assert!(
        !core::is_asked(reads, now, now),
        "a part is asked for again with the versions the page has"
    );
}
