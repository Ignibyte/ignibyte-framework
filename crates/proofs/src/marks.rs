//! What Kani proves of which fields a stale edit form names as changed.

#[path = "../../recipes/recipes/shell/templates/page_marks.rs"]
mod marks;

/// The most fields a form is proved with.
const FIELDS: usize = 3;

/// A field is named as changed exactly when its mark now is other than the one
/// at its place in the form that was posted, or that form had no mark there; and
/// a form that meets the values it was opened with names none.
/// It is proved of up to three fields, with marks of any value, and a posted
/// form of any length up to three.
#[kani::proof]
#[kani::unwind(5)]
fn a_stale_form_names_the_fields_that_changed() {
    let seen: [u32; FIELDS] = kani::any();
    let now: [u32; FIELDS] = kani::any();
    let (seen_len, now_len): (usize, usize) = (kani::any(), kani::any());
    kani::assume(seen_len <= FIELDS && now_len <= FIELDS);
    let (Some(seen), Some(now)) = (seen.get(..seen_len), now.get(..now_len)) else {
        return;
    };
    let changed = marks::changed(seen, now);
    assert!(
        changed.len() == now.len(),
        "a field is left out or named twice"
    );
    for (place, is_changed) in changed.iter().enumerate() {
        assert!(
            *is_changed == (seen.get(place) != now.get(place)),
            "a field is named unlike its marks"
        );
    }
    assert!(
        marks::changed(now, now)
            .iter()
            .all(|is_changed| !is_changed),
        "an unchanged field is named"
    );
}
