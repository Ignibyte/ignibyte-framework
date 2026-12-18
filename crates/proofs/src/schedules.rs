//! What Kani proves of when a job on a schedule is due.

#[path = "../../recipes/recipes/job/templates/when.rs"]
pub mod when;

use self::when::Every;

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
