//! A job's schedule, in words: what it may say, and from it the period and the
//! offset the app's `src/jobs/when.rs` counts with, and Laravel's cron line.
//! Every schedule is in UTC.

/// Minutes in an hour, a day and a week.
const HOUR: u32 = 60;
/// Minutes in a day.
const DAY: u32 = 1440;
/// Minutes in a week.
const WEEK: u32 = 10_080;

/// The days of the week, from Monday, with their number in a cron line.
const DAYS: [(&str, u32); 7] = [
    ("monday", 1),
    ("tuesday", 2),
    ("wednesday", 3),
    ("thursday", 4),
    ("friday", 5),
    ("saturday", 6),
    ("sunday", 0),
];

/// The day of the week the epoch fell on, as a cron line numbers it: a Thursday.
const EPOCH_DAY: u32 = 4;

/// What a schedule may say.
pub(crate) const SHAPES: &str = "`every <n> minutes` (n a divisor of 60), `hourly at <mm>`, \
                                 `daily at <hh:mm>` or `weekly on <day> at <hh:mm>`, in UTC";

/// A schedule, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct When {
    /// Minutes between two moments it is due.
    pub(crate) period: u32,
    /// Minutes after the epoch of a moment it is due.
    pub(crate) offset: u32,
    /// Laravel's cron line for it.
    pub(crate) cron: String,
}

/// `words` read as a schedule, or why they are none.
pub(crate) fn read(words: &str) -> Result<When, String> {
    let said: Vec<&str> = words.split_whitespace().collect();
    let refused = || format!("`{words}` is no schedule; a schedule is {SHAPES}");
    match said.as_slice() {
        ["every", n, "minutes"] => {
            let n: u32 = n.parse().map_err(|_| refused())?;
            if !(1..=HOUR).contains(&n) || !HOUR.is_multiple_of(n) {
                return Err(refused());
            }
            let cron = if n == 1 {
                "* * * * *".to_owned()
            } else {
                format!("*/{n} * * * *")
            };
            Ok(When {
                period: n,
                offset: 0,
                cron,
            })
        }
        ["hourly", "at", minute] => {
            let minute = number(minute, 0..HOUR).ok_or_else(refused)?;
            Ok(When {
                period: HOUR,
                offset: minute,
                cron: format!("{minute} * * * *"),
            })
        }
        ["daily", "at", time] => {
            let (hour, minute) = time_of_day(time).ok_or_else(refused)?;
            Ok(When {
                period: DAY,
                offset: hour * HOUR + minute,
                cron: format!("{minute} {hour} * * *"),
            })
        }
        ["weekly", "on", day, "at", time] => {
            let (hour, minute) = time_of_day(time).ok_or_else(refused)?;
            let lower = day.to_lowercase();
            let (_, number) = DAYS
                .iter()
                .find(|(name, _)| *name == lower)
                .ok_or_else(refused)?;
            let days = (number + 7 - EPOCH_DAY) % 7;
            Ok(When {
                period: WEEK,
                offset: days * DAY + hour * HOUR + minute,
                cron: format!("{minute} {hour} * * {number}"),
            })
        }
        _ => Err(refused()),
    }
}

/// `text` as a number of two digits in `range`.
fn number(text: &str, range: std::ops::Range<u32>) -> Option<u32> {
    let is_two = text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_digit());
    let value: u32 = text.parse().ok()?;
    (is_two && range.contains(&value)).then_some(value)
}

/// `text` as `hh:mm`.
fn time_of_day(text: &str) -> Option<(u32, u32)> {
    let (hour, minute) = text.split_once(':')?;
    Some((number(hour, 0..24)?, number(minute, 0..HOUR)?))
}
