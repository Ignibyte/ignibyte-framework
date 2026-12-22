//! A job's schedule, in words: what it may say, and from it the period and the
//! offset the app's `src/jobs/when.rs` counts with, and Laravel's cron line. A
//! schedule is in UTC, but a daily or a weekly one that names a zone, which the
//! app reads by that zone's clocks (`src/jobs/schedule/zoned.rs`).

use jiff::tz::TimeZoneDatabase;

/// Minutes in an hour, a day and a week.
const HOUR: u32 = 60;
/// Minutes in a day.
const DAY: u32 = 1440;
/// Minutes in a week.
const WEEK: u32 = 10_080;

/// The days of the week, from Monday, with their number in a cron line.
const DAYS: [(&str, u32); 7] = [
    ("Monday", 1),
    ("Tuesday", 2),
    ("Wednesday", 3),
    ("Thursday", 4),
    ("Friday", 5),
    ("Saturday", 6),
    ("Sunday", 0),
];

/// The day of the week the epoch fell on, as a cron line numbers it: a Thursday.
const EPOCH_DAY: u32 = 4;

/// What a schedule may say.
pub(crate) const SHAPES: &str = "`every <n> minutes` (n a divisor of 60), `hourly at <mm>`, \
                                 `daily at <hh:mm>` or `weekly on <day> at <hh:mm>`, in UTC; the last \
                                 two may end with a zone, as `daily at 18:00 America/Chicago`";

/// The zone a schedule is in when it names none.
const UTC: &str = "UTC";

/// The name IANA gives to no place, which a database may still hold.
const UNKNOWN: &str = "Etc/Unknown";

/// A schedule, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum When {
    /// One in UTC, whose moments are all as far apart.
    Every {
        /// Minutes between two moments it is due.
        period: u32,
        /// Minutes after the epoch of a moment it is due.
        offset: u32,
        /// Laravel's cron line for it.
        cron: String,
    },
    /// One at a time of day in a zone.
    Zoned {
        /// The zone, by its IANA name.
        zone: String,
        /// The hour there.
        hour: u32,
        /// The minute.
        minute: u32,
        /// The day of the week there, as `Monday`; each day when none.
        day: Option<&'static str>,
    },
}

/// `words` read as a schedule, or why they are none.
pub(crate) fn read(words: &str) -> Result<When, String> {
    let said: Vec<&str> = words.split_whitespace().collect();
    let refused = || format!("`{words}` is no schedule; a schedule is {SHAPES}");
    let (said, zone) = match said.as_slice() {
        [said @ .., zone] if matches!(said, ["daily", "at", _] | ["weekly", "on", _, "at", _]) => {
            (said, in_zone(words, zone)?)
        }
        ["every", _, "minutes", _] | ["hourly", "at", _, _] => {
            return Err(format!(
                "`{words}` is no schedule: a zone goes with `daily` and `weekly` alone; a schedule \
                 is {SHAPES}"
            ));
        }
        said => (said, None),
    };
    match said {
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
            Ok(When::Every {
                period: n,
                offset: 0,
                cron,
            })
        }
        ["hourly", "at", minute] => {
            let minute = number(minute, 0..HOUR).ok_or_else(refused)?;
            Ok(When::Every {
                period: HOUR,
                offset: minute,
                cron: format!("{minute} * * * *"),
            })
        }
        ["daily", "at", time] => {
            let (hour, minute) = time_of_day(time).ok_or_else(refused)?;
            if let Some(zone) = zone {
                return Ok(When::Zoned {
                    zone,
                    hour,
                    minute,
                    day: None,
                });
            }
            Ok(When::Every {
                period: DAY,
                offset: hour * HOUR + minute,
                cron: format!("{minute} {hour} * * *"),
            })
        }
        ["weekly", "on", day, "at", time] => {
            let (hour, minute) = time_of_day(time).ok_or_else(refused)?;
            let (name, number) = DAYS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(day))
                .ok_or_else(refused)?;
            if let Some(zone) = zone {
                return Ok(When::Zoned {
                    zone,
                    hour,
                    minute,
                    day: Some(name),
                });
            }
            let days = (number + 7 - EPOCH_DAY) % 7;
            Ok(When::Every {
                period: WEEK,
                offset: days * DAY + hour * HOUR + minute,
                cron: format!("{minute} {hour} * * {number}"),
            })
        }
        _ => Err(refused()),
    }
}

/// The zone `name` that the schedule `words` ends with; none when it is UTC, which
/// a schedule is in anyway. It is spelled as IANA spells it, which every system's
/// database can be asked for.
fn in_zone(words: &str, name: &str) -> Result<Option<String>, String> {
    if name == UTC {
        return Ok(None);
    }
    let is_known = name != UNKNOWN
        && TimeZoneDatabase::bundled()
            .get(name)
            .is_ok_and(|zone| zone.iana_name() == Some(name));
    if is_known {
        Ok(Some(name.to_owned()))
    } else {
        Err(format!(
            "`{words}` is no schedule: `{name}` is no zone; write one by its IANA name, as \
             `America/Chicago`"
        ))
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
