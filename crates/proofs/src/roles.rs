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

/// A field that is for some roles is seen by a user of one of them alone, and
/// one that is for none in particular by everyone. It is proved of two such
/// fields and a third, each for up to two roles of any 256.
#[kani::proof]
#[kani::unwind(6)]
fn a_field_is_seen_by_who_is_named() {
    let (cost, note): ([u8; 2], [u8; 2]) = (kani::any(), kani::any());
    let (some, others): (usize, usize) = (kani::any(), kani::any());
    kani::assume(some <= 2 && others <= 2);
    let private: [(&str, &[u8]); 2] = [("c", &cost[..some]), ("n", &note[..others])];
    let role: Option<u8> = kani::any();
    assert!(
        core::sees(&private, role, "c") == core::allows(&cost[..some], role),
        "a field was shown to a role it is not for, or kept from one it is"
    );
    assert!(
        core::sees(&private, role, "n") == core::allows(&note[..others], role),
        "a later field was held to the roles of another"
    );
    assert!(
        core::sees(&private, role, "t"),
        "a field that is everyone's was kept from someone"
    );
}
