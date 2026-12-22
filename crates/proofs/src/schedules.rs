//! What Kani proves of when a job on a schedule is due.

#[path = "../../recipes/recipes/job/templates/when.rs"]
pub mod when;

use self::when::Every;
use self::when::after;
use self::when::before;
use self::when::each;
use self::when::first;
use self::when::last;

/// The most moments a schedule in a zone is searched for: the days looked at in
/// `zoned.rs`, eight on either side of one.
const MOMENTS: usize = 17;

/// Every period a schedule may have, in minutes: `every <n> minutes` for each
/// divisor of 60, an hour, a day and a week (`crates/recipes/src/schedule.rs`).
const PERIODS: [u32; 14] = [1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30, 60, 1440, 10_080];

/// The moment a run is for is one the schedule is due at, at or before the
/// moment it was asked at, and less than a period before it; the next is the
/// first after it. So the scheduler a little late, or a run by hand at any
/// minute of a day, is for that day's moment, and two runs in one period are
/// for one moment. It is proved of every period a schedule may have, at any
/// offset, and any minute from its first moment to a week short of the last a
/// `u32` holds.
#[kani::proof]
#[kani::unwind(15)]
fn the_moment_a_run_is_for_is_due() {
    for period in PERIODS {
        let offset: u32 = kani::any();
        let minute: u32 = kani::any();
        kani::assume(offset < period);
        kani::assume(minute >= offset && minute <= u32::MAX - 2 * 10_080);
        let every = Every { period, offset };
        let found = every.due(minute);
        assert!(
            found.is_some(),
            "a schedule has no moment at or before a minute it is asked at"
        );
        let Some(due) = found else {
            return;
        };
        assert!(due <= minute, "a run is for a moment after it was asked");
        assert!(
            minute - due < period,
            "a run is for a moment a period or more before it"
        );
        assert!(
            due >= offset && (due - offset) % period == 0,
            "a run is for a moment the schedule is not due at"
        );
        assert!(
            every.next(minute) == Some(due + period),
            "the next moment is not a period after the last"
        );
    }
}

/// Whether `found` is the nearest moment at `at` or before, as far as `seen`
/// tells, a moment looked at: it is no moment to come, and `seen` is after `at` or
/// no nearer. Of an arbitrary `seen` it says so of every one.
fn is_last(found: Option<i64>, seen: i64, at: i64) -> bool {
    found.is_none_or(|due| due <= at) && (seen > at || found.is_some_and(|due| due >= seen))
}

/// The same of the nearest moment after `at`.
fn is_first(found: Option<i64>, seen: i64, at: i64) -> bool {
    found.is_none_or(|next| next > at) && (seen <= at || found.is_some_and(|next| next <= seen))
}

/// The loop of [`last`] and [`first`] takes one step for each moment, in its turn
/// and none left out, each from what the one before it found, the first from none,
/// and gives what the last found. It is proved of any step, as each here finds
/// whatever it likes, and of any moments, as many as a week and a day on either
/// side give, or fewer.
#[kani::proof]
#[kani::unwind(19)]
fn every_moment_is_looked_at_in_its_turn() {
    let all: [i64; MOMENTS] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= MOMENTS);
    let moments = all.get(..count).unwrap_or_default();
    let mut looked: usize = 0;
    let mut held: Option<i64> = None;
    let found = each(moments, |given, moment| {
        assert!(given == held, "a step is not given what the last one found");
        assert!(
            all.get(looked) == Some(&moment),
            "a moment is not looked at in its turn"
        );
        looked += 1;
        held = kani::any();
        held
    });
    assert!(looked == count, "a moment is not looked at");
    assert!(
        found == held,
        "what the last step found is not what is given"
    );
}

/// Of the moments of a schedule in a zone, however many, in any order, two of them
/// the same or not, the one a run is for is the nearest at or before the moment
/// asked at, and there is none only when every one is after it. So a run is for no
/// moment to come, and none is passed over.
///
/// It is an induction over the loop of [`last`]. With no moments there is none.
/// What was found so far is the nearest of those looked at, `seen` being any one
/// of them; one step, with any next moment, leaves it the nearest of those and of
/// the next, and gives one of the two. And [`last`] is
/// those steps, one for each moment in its turn, from none
/// (`every_moment_is_looked_at_in_its_turn`).
#[kani::proof]
#[kani::unwind(4)]
fn the_last_moment_is_the_nearest_before() {
    let at: i64 = kani::any();
    assert!(
        last(&[], at).is_none(),
        "a run is for a moment of no schedule"
    );

    let found: Option<i64> = kani::any();
    let seen: i64 = kani::any();
    let moment: i64 = kani::any();
    let next = before(found, moment, at);
    assert!(
        next == found || next == Some(moment),
        "a run is for a moment the schedule has not"
    );
    if found.is_none_or(|due| due <= at) {
        assert!(
            is_last(next, moment, at),
            "a moment nearer to the one asked at was passed over"
        );
    }
    if is_last(found, seen, at) {
        assert!(
            is_last(next, seen, at),
            "a moment nearer to the one asked at was let go"
        );
    }

    let (one, two): (i64, i64) = (kani::any(), kani::any());
    let once = before(None, one, at);
    assert!(
        last(&[one], at) == once && last(&[one, two], at) == before(once, two, at),
        "`last` does not go by this step, or not from none"
    );
}

/// The next moment is the nearest after the one asked at, never that one itself,
/// and there is none only when no moment is after it. So a moment is never both
/// the last and the next: `schedule:list` shows the one to come while the last is
/// being queued. It is the same induction, over the loop of [`first`].
#[kani::proof]
#[kani::unwind(4)]
fn the_first_moment_is_the_nearest_after() {
    let at: i64 = kani::any();
    assert!(first(&[], at).is_none(), "no schedule has a next moment");

    let found: Option<i64> = kani::any();
    let seen: i64 = kani::any();
    let moment: i64 = kani::any();
    let next = after(found, moment, at);
    assert!(
        next == found || next == Some(moment),
        "the next moment is one the schedule has not"
    );
    if found.is_none_or(|next| next > at) {
        assert!(
            is_first(next, moment, at),
            "the next moment is not the nearest after the one asked at"
        );
    }
    if is_first(found, seen, at) {
        assert!(
            is_first(next, seen, at),
            "a moment nearer to the one asked at was let go"
        );
    }

    let (one, two): (i64, i64) = (kani::any(), kani::any());
    let once = after(None, one, at);
    assert!(
        first(&[one], at) == once && first(&[one, two], at) == after(once, two, at),
        "`first` does not go by this step, or not from none"
    );
}
