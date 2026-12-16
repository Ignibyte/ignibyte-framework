//! What Kani proves of who may do what by role, for every app with roles.

#[path = "../../recipes/recipes/role/templates/core.rs"]
pub mod core;

/// The most roles a spec names in what is proved.
const NAMED: usize = 4;

/// A role may do a thing exactly when the spec names it there: no pair of a
/// role and an action is allowed that is not named, a user with no role may do
/// nothing, and where none is named no one may. A role stands here as a
/// number, any of 256, and a spec names up to [`NAMED`] of them.
#[kani::proof]
#[kani::unwind(6)]
fn a_role_may_do_what_is_named_alone() {
    let all: [u8; NAMED] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= NAMED);
    let named = &all[..count];
    let role: Option<u8> = kani::any();
    let mut is_named = false;
    for one in named {
        if role == Some(*one) {
            is_named = true;
        }
    }
    assert!(
        core::allows(named, role) == is_named,
        "a role was allowed what the spec does not name, or refused what it does"
    );
}
