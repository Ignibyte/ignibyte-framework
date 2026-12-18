//! What Kani proves of what a feed writes.

#[path = "../../recipes/recipes/feed/templates/core.rs"]
pub mod core;

use self::core::Written;

/// The entities XML text may be written with, and the character each stands
/// for.
const ENTITIES: [(&str, char); 5] = [
    ("&amp;", '&'),
    ("&lt;", '<'),
    ("&gt;", '>'),
    ("&quot;", '"'),
    ("&apos;", '\''),
];

/// Whether XML 1.0 allows `one`, by its `Char`: a tab, a line feed, a
/// carriage return, then the code points from U+0020 but the surrogates,
/// U+FFFE and U+FFFF.
fn allowed(one: char) -> bool {
    let point = u32::from(one);
    point == 0x9
        || point == 0xA
        || point == 0xD
        || (0x20..=0xD7FF).contains(&point)
        || (0xE000..=0xFFFD).contains(&point)
        || (0x1_0000..=0x10_FFFF).contains(&point)
}

/// Every character is written as an XML reader reads it back: `&`, `<`, `>`,
/// `"` and `'` as the entity that stands for it, any other XML allows as it is,
/// and one XML does not allow not at all. A text is written a character at a
/// time, so an element or an attribute holds whatever a field holds, but for
/// what no XML can. It is proved of any character.
#[kani::proof]
fn a_character_is_read_back_from_its_xml() {
    let one: char = kani::any();
    assert!(
        core::is_allowed(one) == allowed(one),
        "a character XML allows is left out, or one it does not is kept"
    );
    let is_markup = matches!(one, '&' | '<' | '>' | '"' | '\'');
    match core::written(one) {
        Written::As(entity) => assert!(
            ENTITIES.contains(&(entity, one)),
            "a character is written as an entity that does not stand for it"
        ),
        Written::Kept => assert!(
            allowed(one) && !is_markup,
            "markup, or a character XML does not allow, is written as it is"
        ),
        Written::Left => assert!(!allowed(one), "a character XML allows is left out"),
    }
}
