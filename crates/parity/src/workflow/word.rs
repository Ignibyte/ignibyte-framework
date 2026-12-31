//! What a word of an exchange may be. A name goes as it is; anything a person may have
//! written goes by its digest.

/// The longest name, in bytes.
const LONGEST: usize = 200;

/// What a word that is kept back begins with, before its digest.
const WITHHELD: &str = "withheld:";

/// What the digest of a sitting begins with, as an actor.
const SITTING: &str = "sitting:";

/// The marks a name may have beside letters and digits.
const MARKS: &str = "_-./:{}#*+";

/// Whether `text` is a name: one word of letters, digits and [`MARKS`]. An address of a
/// person's mail, a sentence and a quoted heading are none.
pub(super) fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= LONGEST
        && text
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || MARKS.contains(one))
}

/// `text` when it is a name, and else its digest.
pub(super) fn named(text: &str) -> String {
    if is_name(text) {
        text.to_owned()
    } else {
        format!("{WITHHELD}{}", rustal_wf::digest(text))
    }
}

/// Whether `text` is one part of a path, so that a run's name leads to no other folder.
pub(super) fn is_component(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= LONGEST
        && text
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || one == '-' || one == '_')
}

/// The actor a sitting is. A native record has its digest there, or nothing when it did
/// not know; anything else is kept back.
pub(super) fn sitting(text: &str) -> String {
    if text.trim().is_empty() {
        return super::UNRECORDED.to_owned();
    }
    let digest = if rustal_wf::is_digest(text) {
        text.to_owned()
    } else {
        rustal_wf::digest(text)
    };
    format!("{SITTING}{digest}")
}

/// Whether `text` is an actor: nobody the record has, or a sitting by its digest.
pub(super) fn is_actor(text: &str) -> bool {
    text == super::UNRECORDED || text.strip_prefix(SITTING).is_some_and(rustal_wf::is_digest)
}
