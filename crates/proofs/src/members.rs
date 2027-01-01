//! What Kani proves of who may change a member, who may be turned off, and whose
//! role may change, from a members page.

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

/// A change of a member is written only when the one who asks may still open the page,
/// the member is as they saw them, and someone who may open it stays; and always then.
/// One who may not is refused before they are told that anything changed, and one who
/// saw it out of date before they are told of the last. It is proved of any up to four
/// who may open the page, and of any two members.
#[kani::proof]
#[kani::unwind(6)]
fn a_member_is_changed_by_one_who_may_as_they_saw_them() {
    let ids: [u64; HOLDERS] = kani::any();
    let count: usize = kani::any();
    kani::assume(count <= HOLDERS);
    let Some(holders) = ids.get(..count) else {
        return;
    };
    let (asking, target): (u64, u64) = (kani::any(), kani::any());
    let (is_as_shown, keeps): (bool, bool) = (kani::any(), kani::any());
    let may = holders.iter().any(|holder| *holder == asking);
    let stays = keeps || holders.iter().any(|holder| *holder != target);
    let due = match (may, is_as_shown, stays) {
        (false, _, _) => core::Verdict::Refused,
        (true, false, _) => core::Verdict::Stale,
        (true, true, false) => core::Verdict::Last,
        (true, true, true) => core::Verdict::Written,
    };
    assert!(
        core::verdict(asking, target, holders, is_as_shown, keeps) == due,
        "a member was changed by one who may not, or over what they had not seen, or the last was let go"
    );
}
