//! The `OfficeHours` check. This file is the app's: `ignibyte make:check` wrote it once.

use laravel::time::civil::Time;

/// The desk is open from 09:00 to 18:00.
///
/// The field's own rules are asked beside it: it is given only a time of day
/// that reads, a whole minute, and one that does not is refused as no time.
///
/// # Errors
///
/// What the form says at the field, where `:attribute` is the field's name in
/// words.
pub fn check(time: Time) -> Result<(), String> {
    // Say here what is refused, and take this out: it refuses every time, so
    // that a check no one wrote is not taken for one that passed.
    Err(format!(
        "The :attribute {time} has no check yet: `OfficeHours` is not written."
    ))
}
