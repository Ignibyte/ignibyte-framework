//! What Kani proves of what a request of Tessera's is answered with, for every
//! app.

#[path = "../../recipes/recipes/shell/templates/page_core.rs"]
mod core;

/// A layout's regions, its own first.
const REGIONS: [&str; 3] = ["a", "b", "c"];

/// The one that follows the first.
const FOLLOWS: &str = "c";

/// A region is answered alone to a page of the same layout, and to no other; one
/// the layout has not makes the answer the whole page; and what is sent is what
/// was asked for, with what follows the first region. It is proved of up to two
/// targets of one letter each, any of ASCII's.
#[kani::proof]
#[kani::unwind(5)]
fn a_region_is_sent_to_who_asked_for_it() {
    let (one, other): ([u8; 1], [u8; 1]) = (kani::any(), kani::any());
    kani::assume(one.is_ascii() && other.is_ascii());
    let names = [
        std::str::from_utf8(&one).unwrap_or_default(),
        std::str::from_utf8(&other).unwrap_or_default(),
    ];
    let count: usize = kani::any();
    kani::assume(count <= names.len());
    let asked = &names[..count];
    let is_same: bool = kani::any();

    let is_region = |name: u8| (b'a'..=b'c').contains(&name);
    let is_known = (count < 1 || is_region(one[0])) && (count < 2 || is_region(other[0]));
    assert!(
        core::is_partial(is_same, asked, &REGIONS) == (is_same && count > 0 && is_known),
        "a region was sent to another layout or for a name it has not, or kept from who asked"
    );
    let is_asked = |name: u8| (count > 0 && one[0] == name) || (count > 1 && other[0] == name);
    for (region, name) in REGIONS.into_iter().zip([b'a', b'b', b'c']) {
        assert!(
            core::is_sent(region, asked, REGIONS[0], &[FOLLOWS])
                == (is_asked(name) || (name == b'c' && is_asked(b'a'))),
            "a region was sent that was not asked for, or one was left out"
        );
    }
}

/// The app answers the one version of the protocol it speaks. It is proved of
/// versions up to two letters.
#[kani::proof]
#[kani::unwind(4)]
fn one_version_is_spoken() {
    let bytes: [u8; 2] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    kani::assume(bytes.is_ascii());
    let version = std::str::from_utf8(&bytes[..length]).unwrap_or_default();
    assert!(
        core::speaks(Some(version)) == (length == 1 && bytes[0] == b'2'),
        "a version the app does not speak was let through, or its own refused"
    );
    assert!(
        !core::speaks(None),
        "a request that names no version was let through"
    );
}
