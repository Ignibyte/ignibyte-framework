//! The `ThisCentury` check. This file is the app's: `ignibyte make:check` wrote it once.

use laravel::time::civil::Date;

/// The first year a task may be due in.
const FIRST: i16 = 2000;

/// A task is due in this century: an earlier year is a slip of the keyboard.
///
/// The field's own rules are asked beside it: it is given only a date that
/// reads, and one that does not is refused as no date.
///
/// # Errors
///
/// What the form says at the field, where `:attribute` is the field's name in
/// words.
pub fn check(date: Date) -> Result<(), String> {
    if date.year() < FIRST {
        return Err(format!(
            "The :attribute is in {}; a task is due in {FIRST} or later.",
            date.year()
        ));
    }
    Ok(())
}
