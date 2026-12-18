//! What Kani proves of who may be turned off, and whose role may change, from a
//! members page.

#[path = "../../recipes/recipes/members/templates/core.rs"]
mod core;

/// The most members who may open the page that the proof is run with.
const HOLDERS: usize = 4;

/// A member is turned off only when another who may open the page stays on,
/// and always then: the page is never left with no one who may open it, and no
/// one is kept on but the last. It is proved of any up to four such members,
/// and of any member, one of them or not.
#[kani::proof]
#[kani::unwind(6)]
fn the_last_who_may_manage_members_stays_on() {
    let ids: [u64; HOLDERS] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= HOLDERS);
    let Some(holders) = ids.get(..count) else {
        return;
    };
    let target: u64 = kani::any();
    let stays = holders.iter().any(|holder| *holder != target);
    assert!(
        core::may_turn_off(target, holders) == stays,
        "a member was turned off with no other to open the page, or kept on with one"
    );
}

/// A member is given a role that may not open the page only while another who
/// may stays on, and one that may is never refused: the page keeps someone who
/// may open it, and no change is refused but the one that would leave none.
#[kani::proof]
#[kani::unwind(6)]
fn the_last_who_may_manage_members_keeps_a_role_that_may() {
    let ids: [u64; HOLDERS] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= HOLDERS);
    let Some(holders) = ids.get(..count) else {
        return;
    };
    let target: u64 = kani::any();
    let keeps: bool = kani::any();
    let allowed = keeps || holders.iter().any(|holder| *holder != target);
    assert!(
        core::may_change_role(target, holders, keeps) == allowed,
        "a role was taken from the last who may open the page, or a change refused that left one"
    );
}
