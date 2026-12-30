//! What excuses a draft, told in whole records: one return alone, of the passage as it
//! is now, to the sitting that wrote the draft, before it did.

use rustal_wf::Instant;
use rustal_wf::Standpoint;
use rustal_wf::standpoint;

/// The passage came back to `sitting` in `version`.
const fn returned(sitting: &'static str, version: &'static str) -> Instant<&'static str> {
    Instant::Returned {
        sitting,
        passage: "deposit",
        version,
    }
}

/// The draft was seen in `form`, written in `sitting`.
const fn appeared(sitting: Option<&'static str>, form: &'static str) -> Instant<&'static str> {
    Instant::Appeared {
        sitting,
        draft: "floor",
        form,
    }
}

#[test]
fn one_return_excuses_a_draft_and_no_two_that_share_it() -> Result<(), String> {
    let mine = Some("mine");
    let cases: [(&str, &[Instant<&str>], Standpoint); 10] = [
        (
            "read and decided",
            &[returned("mine", "new"), appeared(mine, "1")],
            Standpoint::Stands,
        ),
        (
            "mine is old, and another's is new",
            &[
                returned("mine", "old"),
                returned("other", "new"),
                appeared(mine, "1"),
            ],
            Standpoint::Stale,
        ),
        (
            "mine is old, and mine is new after",
            &[
                returned("mine", "old"),
                appeared(mine, "1"),
                returned("mine", "new"),
            ],
            Standpoint::Stale,
        ),
        (
            "both are mine",
            &[
                returned("mine", "old"),
                returned("mine", "new"),
                appeared(mine, "1"),
            ],
            Standpoint::Stands,
        ),
        (
            "another's alone",
            &[returned("other", "new"), appeared(mine, "1")],
            Standpoint::Unreturned,
        ),
        (
            "after alone",
            &[appeared(mine, "1"), returned("mine", "new")],
            Standpoint::Late,
        ),
        (
            "seen again in the same form",
            &[
                appeared(mine, "1"),
                returned("mine", "new"),
                appeared(mine, "1"),
            ],
            Standpoint::Late,
        ),
        (
            "seen again in another form",
            &[
                appeared(mine, "0"),
                returned("mine", "new"),
                appeared(mine, "1"),
            ],
            Standpoint::Stands,
        ),
        (
            "written by no one sitting",
            &[returned("mine", "new"), appeared(None, "1")],
            Standpoint::Outside,
        ),
        ("nothing", &[appeared(mine, "1")], Standpoint::Unreturned),
    ];
    for (name, record, wanted) in cases {
        let found = standpoint(record, "floor", "1", "deposit", "new");
        if found != wanted {
            return Err(format!(
                "{name}: it is {wanted:?}, and the law says {found:?}"
            ));
        }
    }
    Ok(())
}
