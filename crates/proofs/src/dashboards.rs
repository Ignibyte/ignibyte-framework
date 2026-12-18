//! What Kani proves of which month a dashboard counts a row in, of the months a
//! range covers, and of the panel that is asked for alone.

#[path = "../../recipes/recipes/dashboard/templates/core.rs"]
pub mod core;

/// The years a month is proved of: any a date of the app's may have.
const YEARS: std::ops::RangeInclusive<i32> = 1..=9999;

/// The most months a chart shows.
const MOST: i32 = 24;

/// A month and its year are one number, and that number is that month and that year
/// again: no two months share a place, and none is lost.
#[kani::proof]
fn a_month_is_named_by_its_number() {
    let (year, month): (i32, i32) = (kani::any(), kani::any());
    kani::assume(YEARS.contains(&year) && (1..=12).contains(&month));
    let number = core::number(year, month);
    assert!(
        core::named(number) == (year, month),
        "a month's number names another month"
    );
}

/// A row's month has a place among the `count` months that end with `now` exactly when
/// it is one of them, and its place is how many of them come before it.
#[kani::proof]
fn a_row_is_counted_in_its_own_month() {
    let (number, now, count): (i32, i32, i32) = (kani::any(), kani::any(), kani::any());
    let (first, last) = (
        core::number(*YEARS.start(), 1),
        core::number(*YEARS.end(), 12),
    );
    kani::assume((first..=last).contains(&number) && (first..=last).contains(&now));
    kani::assume((2..=MOST).contains(&count));
    let is_shown = number <= now && number > now - count;
    match core::place(number, now, count) {
        Some(place) => assert!(
            is_shown && i32::try_from(place).ok() == Some(number - (now - count + 1)),
            "a row was counted in a month it is not of"
        ),
        None => assert!(!is_shown, "a row of a month that is shown was not counted"),
    }
}

/// A range covers each of its months, both ends counted, when they are no more than a
/// chart shows; more, it covers that many, the last of them; and never none.
#[kani::proof]
fn a_range_covers_its_months() {
    let (first, last): (i32, i32) = (kani::any(), kani::any());
    let (earliest, latest) = (
        core::number(*YEARS.start(), 1),
        core::number(*YEARS.end(), 12),
    );
    kani::assume((earliest..=latest).contains(&first) && (earliest..=latest).contains(&last));
    let span = core::span(first, last, MOST);
    let months = last - first + 1;
    let expected = if months < 1 {
        1
    } else if months > MOST {
        MOST
    } else {
        months
    };
    assert!(span == expected, "a range covers another number of months");
}

/// What is answered alone is one of the page's own panels, named after the `/` of what
/// was asked for; nothing else is.
#[kani::proof]
#[kani::unwind(6)]
fn a_panel_alone_is_one_of_the_page() {
    let bytes: [u8; 4] = kani::any();
    for one in bytes {
        kani::assume(matches!(one, b'/' | b'a' | b'b'));
    }
    let asked = std::str::from_utf8(&bytes).unwrap_or_default();
    let names = ["a", "ab"];
    let alone = core::alone(asked, &names);
    let after = asked.split_once('/').map(|(_, after)| after);
    assert!(
        alone
            == after
                .filter(|after| names.contains(after))
                .and_then(|after| names.iter().copied().find(|name| *name == after)),
        "a panel was answered alone that was not asked for, or is not the page's"
    );
}
