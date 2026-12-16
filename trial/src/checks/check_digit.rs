//! The `CheckDigit` check. This file is the app's: `ignibyte make:check` wrote it once.

/// The last digit is the last one of the sum of the others.
///
/// The field's other rules are asked beside it: the text may be of any
/// length, and it is not blank.
///
/// # Errors
///
/// What the form says at the field, where `:attribute` is the field's name in
/// words.
pub fn check(text: &str) -> Result<(), String> {
    let digits: Option<Vec<u32>> = text.chars().map(|one| one.to_digit(10)).collect();
    // The field's pattern says that it is digits.
    let Some((last, others)) = digits.as_deref().and_then(<[u32]>::split_last) else {
        return Ok(());
    };
    if others.iter().sum::<u32>() % 10 == *last {
        Ok(())
    } else {
        Err("The :attribute does not add up: look for a wrong digit.".to_owned())
    }
}
