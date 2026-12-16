//! The `CheckDigit` check. This file is the app's: `ignibyte make:check` wrote it once.

/// The last character is the sum of the others.
///
/// The field's other rules are asked beside it: the text may be of any
/// length, and it is not blank.
///
/// # Errors
///
/// What the form says at the field, where `:attribute` is the field's name in
/// words.
pub fn check(text: &str) -> Result<(), String> {
    // Say here what is refused, and take this out: it refuses every text, so
    // that a check no one wrote is not taken for one that passed.
    Err(format!(
        "The :attribute `{text}` has no check yet: `CheckDigit` is not written."
    ))
}
