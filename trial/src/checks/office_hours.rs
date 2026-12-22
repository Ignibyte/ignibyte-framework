//! The `OfficeHours` check. This file is the app's: `ignibyte make:check` wrote it once.

use laravel::time::civil::{self, Time};

/// When the desk opens, and the first a visitor is called back.
const OPENS: Time = civil::time(8, 0, 0, 0);

/// When the desk closes, and the last.
const CLOSES: Time = civil::time(18, 0, 0, 0);

/// The desk calls back from 08:00 to 18:00.
///
/// The field's own rules are asked beside it: it is given only a time of day
/// that reads, a whole minute, and one that does not is refused as no time.
///
/// # Errors
///
/// What the form says at the field, where `:attribute` is the field's name in
/// words.
pub fn check(time: Time) -> Result<(), String> {
    if time < OPENS || time > CLOSES {
        return Err("The :attribute is outside 08:00 to 18:00, when the desk calls back.".to_owned());
    }
    Ok(())
}
