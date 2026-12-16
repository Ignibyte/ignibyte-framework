//! What Kani proves of where a block stands.

#[path = "../../recipes/recipes/block/templates/core.rs"]
pub mod core;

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
