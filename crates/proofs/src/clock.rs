//! What Kani proves of a time of day: which texts are one, and that none is said
//! as another.

#[path = "../../recipes/recipes/shell/templates/page_clock.rs"]
mod clock;

/// The longest text it is proved of: a column's `HH:MM:SS`.
const LONGEST: usize = 8;

/// The digit `one` is; none for another byte.
fn digit(one: u8) -> Option<u8> {
    (b'0'..=b'9').contains(&one).then(|| one - b'0')
}

/// The hour and the minute `bytes` say, when they are five: two digits, a colon,
/// and two digits, under 24 and under 60.
fn expected(bytes: &[u8]) -> Option<(u8, u8)> {
    let &[tens, ones, b':', tenth, last] = bytes else {
        return None;
    };
    let hour = digit(tens)? * 10 + digit(ones)?;
    let minute = digit(tenth)? * 10 + digit(last)?;
    (hour <= 23 && minute <= 59).then_some((hour, minute))
}

/// A text is read as a time of day exactly when it is `HH:MM`, from `00:00` to
/// `23:59`, and as the hour and the minute it says. It is proved of every text of up
/// to eight bytes.
#[kani::proof]
#[kani::unwind(10)]
fn a_time_is_its_hour_and_its_minute() {
    let bytes: [u8; LONGEST] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= LONGEST);
    let Some(Ok(text)) = bytes.get(..length).map(str::from_utf8) else {
        return;
    };
    assert!(
        clock::read(text) == expected(text.as_bytes()),
        "a text is read as a time it does not say, or a time is not read"
    );
}

/// A kept time is said as itself, or without the `:00` of a whole minute: seconds
/// are never left out. It is proved of every text of up to eight bytes.
#[kani::proof]
#[kani::unwind(10)]
fn a_time_is_never_said_as_another() {
    let bytes: [u8; LONGEST] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= LONGEST);
    let Some(Ok(text)) = bytes.get(..length).map(str::from_utf8) else {
        return;
    };
    let said = clock::said(text).as_bytes();
    let kept = text.as_bytes();
    match kept.strip_suffix(b":00") {
        Some(minute) if expected(minute).is_some() => {
            assert!(said == minute, "a whole minute is said with its seconds");
        }
        _ => assert!(said == kept, "a time is said without its seconds"),
    }
}
