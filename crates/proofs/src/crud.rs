//! What Kani proves of the decisions every crud makes, for every app.
//!
//! The Lean model of who may see a row (`lean/Laws/Rows.lean`) has two of
//! them as its own, `access` and `fresh`. What is proved of [`core::access`]
//! and [`core::save`] here is what it says of those.

#[path = "../../recipes/recipes/crud/templates/core.rs"]
pub mod core;

use self::core::Again;
use self::core::Save;

/// A row is its owner's, and no other user's.
#[kani::proof]
fn a_row_is_its_owners_alone() {
    let owner: u64 = kani::any();
    let user: u64 = kani::any();
    assert!(
        core::access(owner, user) == (owner == user),
        "a row was shown to another, or kept from its owner"
    );
}

/// An id is let through exactly when a signed column can hold it, so the
/// number the database is asked for is the number the user gave.
#[kani::proof]
fn an_id_let_through_fits_its_column() {
    let id: u64 = kani::any();
    assert!(
        core::held(id) == (id >> 63 == 0),
        "an id no column holds was let through, or one it holds was not"
    );
}

/// A row's id is read back from the text its control offers for it: a name,
/// a space, `#` and the id. It is proved of a name of one byte of ASCII, or none,
/// and of ids below a thousand.
#[kani::proof]
#[kani::unwind(8)]
fn a_row_is_named_by_the_digits_after_its_mark() {
    let id: u64 = kani::any();
    kani::assume(id < 1000);
    let first: u8 = kani::any();
    kani::assume(first.is_ascii());
    let mut text = [0_u8; 6];
    let mut at = 0;
    if kani::any() {
        text[0] = first;
        at = 1;
    }
    text[at] = b' ';
    text[at + 1] = b'#';
    at += 2;
    let count = if id >= 100 {
        3
    } else if id >= 10 {
        2
    } else {
        1
    };
    let mut rest = id;
    for place in (0..count).rev() {
        text[at + place] = b'0' + u8::try_from(rest % 10).unwrap_or_default();
        rest /= 10;
    }
    let text = std::str::from_utf8(&text[..at + count]).unwrap_or_default();
    assert!(
        core::named(text) == Some(id),
        "the id offered with a name was not the one read back"
    );
}

/// A text with no `#` names no row by its id, so it is looked for by its name.
/// It is proved of texts up to three bytes of ASCII.
#[kani::proof]
#[kani::unwind(5)]
fn a_text_without_a_mark_names_no_id() {
    let bytes: [u8; 3] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    kani::assume(bytes.is_ascii());
    let text = std::str::from_utf8(&bytes[..length]).unwrap_or_default();
    kani::assume(!text.contains('#'));
    assert!(
        core::named(text).is_none(),
        "a text with no mark named an id"
    );
}

/// Text of at most two bytes, each of them any of ASCII's.
fn any_text(bytes: &[u8; 2]) -> &str {
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    kani::assume(bytes.is_ascii());
    std::str::from_utf8(&bytes[..length]).unwrap_or_default()
}

/// An edit is written only when its form read the version the row has. It is
/// proved of versions up to two bytes; the comparison is `str`'s own.
#[kani::proof]
#[kani::unwind(4)]
fn an_edit_is_written_to_the_row_it_read() {
    let (one, other): ([u8; 2], [u8; 2]) = (kani::any(), kani::any());
    let (current, read) = (any_text(&one), any_text(&other));
    let written = core::save(current, Some(read)) == Save::Write;
    assert!(
        written == (current.as_bytes() == read.as_bytes()),
        "an edit overwrote a version it had not read, or was refused its own"
    );
    assert!(
        core::save(current, None) == Save::Stale,
        "an edit that names no version was written"
    );
}

/// A row that is written again has a later time than the one that was read, whatever the
/// clock says, and the clock's own where that is later. Only a row at the last moment there
/// is has no later one.
#[kani::proof]
fn a_row_written_again_has_a_later_time() {
    let now: i64 = kani::any();
    let read: i64 = kani::any();
    let written = core::after(now, read);
    assert!(
        written > read || read == i64::MAX,
        "two writes of a row had one version"
    );
    assert!(
        now <= read || written == now,
        "a write did not have the clock's time, and that was later"
    );
    assert!(
        now > read || written == read.saturating_add(1),
        "a write was put further off than the next moment"
    );
}

/// A search holds no NUL, and every other character of it stays, in order. It
/// is proved of searches up to two bytes of ASCII.
#[kani::proof]
#[kani::unwind(4)]
fn a_search_loses_its_nuls_alone() {
    let bytes: [u8; 2] = kani::any();
    let given = any_text(&bytes);
    let asked = core::term(Some(given.to_owned()));
    let mut kept = given.bytes().filter(|one| *one != 0);
    for one in asked.bytes() {
        assert!(
            Some(one) == kept.next(),
            "a search kept a NUL, or lost or gained a character"
        );
    }
    assert!(kept.next().is_none(), "a search lost its end");
}

/// A create form that was sent before is answered with its row exactly when its text is
/// the same and its user may read that row; else its user is asked, and why is told
/// apart. No answer adds a row.
#[kani::proof]
fn a_form_sent_again_is_answered_with_its_own_row() {
    let is_same: bool = kani::any();
    let is_there: bool = kani::any();
    let answer = core::again(is_same, is_there);
    assert!(
        (answer == Again::Row) == (is_same && is_there),
        "a form was answered with a row that is not its own, or kept from its own"
    );
    assert!(
        (answer == Again::Changed) == !is_same,
        "a form with other text was not said to have it"
    );
}
