//! What Kani proves of where a block stands.

#[path = "../../recipes/recipes/block/templates/core.rs"]
pub mod core;

#[path = "../../recipes/recipes/block/templates/parts.rs"]
pub mod parts;

/// The longest pattern and route in what is proved.
const LONGEST: usize = 3;

/// A text of up to [`LONGEST`] of the bytes a route has, and `*`.
fn any_path(bytes: &[u8; LONGEST]) -> &str {
    let length: usize = kani::any();
    kani::assume(length <= LONGEST);
    for one in bytes {
        kani::assume(matches!(one, b'/' | b'a' | b'*'));
    }
    std::str::from_utf8(&bytes[..length]).unwrap_or_default()
}

/// What a pattern says, byte by byte: the same path, or one that goes on from
/// what is before the `*` it ends in.
fn says(pattern: &[u8], route: &[u8]) -> bool {
    let is_open = pattern.last() == Some(&b'*');
    let fixed = if is_open {
        pattern.len() - 1
    } else {
        pattern.len()
    };
    if route.len() < fixed {
        return false;
    }
    for at in 0..fixed {
        if pattern[at] != route[at] {
            return false;
        }
    }
    if is_open {
        route.len() > fixed
    } else {
        route.len() == fixed
    }
}

/// A block stands on a page exactly when a pattern of its `pages` covers the
/// page's route and none of its `except` does. It is proved of one of each and
/// a route, up to three bytes long.
#[kani::proof]
#[kani::unwind(5)]
fn a_block_stands_where_its_patterns_say() {
    let (one, two, three): ([u8; 3], [u8; 3], [u8; 3]) = (kani::any(), kani::any(), kani::any());
    let (page, except, route) = (any_path(&one), any_path(&two), any_path(&three));
    let on = says(page.as_bytes(), route.as_bytes());
    let off = says(except.as_bytes(), route.as_bytes());
    assert!(
        core::stands(&[page], &[except], route) == (on && !off),
        "a block stood where its patterns do not say, or not where they do"
    );
    assert!(
        core::stands(&[page], &[], route) == on,
        "a block with no exception was kept from a page of its own"
    );
    assert!(
        !core::stands(&[], &[except], route),
        "a block placed on no page stood on one"
    );
}

/// A block is read when it is asked for, or when it comes with its page; one that
/// waits has its place held; and an answer of blocks alone has no other block. An
/// answer is of blocks alone only for the page of the same user, and only when
/// each thing asked for is one. It is proved of up to two targets of one letter.
#[kani::proof]
#[kani::unwind(4)]
fn a_part_is_read_when_it_is_asked_for() {
    let (waits, is_asked, is_parts): (bool, bool, bool) = (kani::any(), kani::any(), kani::any());
    let due = parts::due(waits, is_asked, is_parts);
    assert!(
        (due == parts::Due::Read) == (is_asked || !(waits || is_parts)),
        "a block was read that nobody asked for, or one that was asked for was not"
    );
    assert!(
        (due == parts::Due::Hold) == (waits && !is_asked && !is_parts),
        "a place was held for a block that does not wait, or none for one that does"
    );

    let (one, other): ([u8; 1], [u8; 1]) = (kani::any(), kani::any());
    kani::assume(one.is_ascii() && other.is_ascii());
    let names = [
        std::str::from_utf8(&one).unwrap_or_default(),
        std::str::from_utf8(&other).unwrap_or_default(),
    ];
    let count: usize = kani::any();
    kani::assume(count <= names.len());
    let is_theirs: bool = kani::any();
    let is_part = |name: u8| name == b'a' || name == b'b';
    let are_parts = (count < 1 || is_part(one[0])) && (count < 2 || is_part(other[0]));
    assert!(
        parts::is_parts(is_theirs, &names[..count], &["a", "b"])
            == (is_theirs && count > 0 && are_parts),
        "blocks were sent to another user's page, or for a name that is none"
    );
}
