//! The naming rules the recipes share: a name's forms, the names Rust or a
//! model refuse, and a migration's version.

use std::ops::Range;
use std::time::SystemTime;

/// The Rust keywords, reserved ones included.
const KEYWORDS: &str = "abstract as async await become box break const continue crate do dyn \
     else enum extern false final fn for gen if impl in let loop macro match mod move mut \
     override priv pub ref return self static struct super trait true try type typeof unsafe \
     unsized use virtual where while yield";

/// The functions `#[model]` generates, which no field may be named: Laravel
/// Rust 0.3.0's `GENERATED`, in `macros/model/src/model.rs`. The list moves
/// with the pin.
const MODEL_METHODS: &str = "query all find find_or_fail find_many first_where create destroy \
     first_or_create update_or_create insert upsert update increment decrement delete fresh \
     refresh is is_not load load_missing load_count load_exists load_sum load_max load_min \
     load_avg without_relations replicate delete_quietly fill quietly factory";

/// The tables Laravel Rust 0.3.0's own migrations make, which are no
/// entity's: `macros/database/src/tables.rs`, its `migrations`, and the
/// starter's `users`. The list moves with the pin.
const LARAVEL_TABLES: &str = "users migrations sessions cache cache_locks jobs failed_jobs \
     job_batches job_batch_jobs features workflow_attributes workflow_resumes workflow_runs \
     workflow_steps workflow_waits";

/// The types a generated file names when a field needs one.
const FIELD_TYPES: &str = "BelongsTo Date Decimal Deserialize Enum Serialize Timestamp Value";

/// The widest line the app's formatter leaves alone (`vite.config.ts`,
/// `fmt.printWidth`).
pub(crate) const TS_WIDTH: usize = 120;

/// The names of Rust's prelude that generated code writes bare.
const PRELUDE: &str = "Box Err None Ok Option Result Self Some String Vec";

/// The length of a version, `yyyy_mm_dd_hhmmss`.
const VERSION_LEN: usize = 17;

/// Whether `name` is a Rust keyword.
pub(crate) fn is_keyword(name: &str) -> bool {
    KEYWORDS.split(' ').any(|keyword| keyword == name)
}

/// Whether `name` is one of Rust's prelude that generated code writes bare.
pub(crate) fn is_prelude(name: &str) -> bool {
    PRELUDE.split(' ').any(|kept| kept == name)
}

/// Whether `name` is an associated function `#[model]` generates.
pub(crate) fn is_model_method(name: &str) -> bool {
    MODEL_METHODS.split(' ').any(|method| method == name)
}

/// Whether `table` is one of Laravel's own.
pub(crate) fn is_laravel_table(table: &str) -> bool {
    LARAVEL_TABLES.split(' ').any(|own| own == table)
}

/// Whether `name` is a type a generated file names for a field.
pub(crate) fn is_field_type(name: &str) -> bool {
    FIELD_TYPES.split(' ').any(|ty| ty == name)
}

/// `words`, in snake case, as a line of text: `sales_report` is `Sales
/// report`.
pub(crate) fn sentence(words: &str) -> String {
    let mut spaced = words.replace('_', " ");
    if let Some(first) = spaced.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    spaced
}

/// Whether `text` is a snake case name: `[a-z][a-z0-9_]*`.
pub(crate) fn is_snake(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Whether `text` is a Pascal case name: `[A-Z][A-Za-z0-9]*`.
pub(crate) fn is_pascal(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase()) && chars.all(|c| c.is_ascii_alphanumeric())
}

/// The file stem of a type: `NoteJson` is `note_json`.
pub(crate) fn snake(ty: &str) -> String {
    let mut out = String::new();
    for (i, c) in ty.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// The type a snake case name names: `note_json` is `NoteJson`.
pub(crate) fn pascal(stem: &str) -> String {
    stem.split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// The table of a snake case name: `es` after `s`, `x`, `z`, `ch` and `sh`,
/// `ies` for a consonant and `y`, and `s` otherwise.
pub(crate) fn plural(name: &str) -> String {
    let sibilant = ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|end| name.ends_with(end));
    if sibilant {
        return format!("{name}es");
    }
    match name.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'i', 'o', 'u']) => format!("{stem}ies"),
        _ => format!("{name}s"),
    }
}

/// A new migration's version: `at`, or else the current UTC second, or one
/// second after `newest` when the clock is not past it.
///
/// # Errors
///
/// `at` is not `yyyy_mm_dd_hhmmss` at a real date and time, or is not later
/// than `newest`, the stem of the app's newest migration.
pub(crate) fn version(at: Option<&str>, newest: Option<&str>) -> Result<String, String> {
    let newest = newest.map(|stem| stem.get(..VERSION_LEN).unwrap_or(stem));
    match at {
        Some(at) if !is_version(at) => Err(format!(
            "`{at}` is not a version: `yyyy_mm_dd_hhmmss`, a real date and time in UTC"
        )),
        Some(at) => match newest {
            Some(newest) if newest >= at => Err(format!(
                "the version {at} is not later than {newest}, the app's newest migration; \
                 migrations run in version order"
            )),
            _ => Ok(at.to_owned()),
        },
        None => {
            let now = now();
            match newest {
                Some(newest) if newest >= now.as_str() => Ok(next_version(newest)),
                _ => Ok(now),
            }
        }
    }
}

/// Whether `text` is `yyyy_mm_dd_hhmmss` at a real date and time.
fn is_version(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == VERSION_LEN
        && bytes.iter().enumerate().all(|(i, byte)| match i {
            4 | 7 | 10 => *byte == b'_',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return false;
    }
    let number = |range: Range<usize>| {
        text.get(range)
            .and_then(|digits| digits.parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    };
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && number(11..13) < 24
        && number(13..15) < 60
        && number(15..17) < 60
}

/// The version one second after the one `stem` starts with, carried into
/// the minute, hour, day, month and year.
pub(crate) fn next_version(stem: &str) -> String {
    let number = |range: Range<usize>| {
        stem.get(range)
            .and_then(|digits| digits.parse::<u32>().ok())
            .unwrap_or_default()
    };
    let (mut year, mut month, mut day) = (number(0..4), number(5..7), number(8..10));
    let (mut hour, mut minute, mut second) = (number(11..13), number(13..15), number(15..17) + 1);
    if second == 60 {
        (second, minute) = (0, minute + 1);
    }
    if minute == 60 {
        (minute, hour) = (0, hour + 1);
    }
    if hour == 24 {
        (hour, day) = (0, day + 1);
    }
    if day > days_in_month(year, month) {
        (day, month) = (1, month + 1);
    }
    if month == 13 {
        (month, year) = (1, year + 1);
    }
    format!("{year:04}_{month:02}_{day:02}_{hour:02}{minute:02}{second:02}")
}

/// The days of `month` in `year`.
fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The current UTC second as a version.
fn now() -> String {
    let [year, month, day, hour, minute, second] = clock();
    format!("{year:04}_{month:02}_{day:02}_{hour:02}{minute:02}{second:02}")
}

/// The current UTC second as RFC 3339 has it.
pub(crate) fn moment() -> String {
    let [year, month, day, hour, minute, second] = clock();
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// The current year, month, day, hour, minute and second in UTC.
fn clock() -> [u64; 6] {
    /// The seconds of a day.
    const DAY: u64 = 86_400;
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (year, month, day) = civil(seconds / DAY);
    let rest = seconds % DAY;
    [year, month, day, rest / 3_600, rest % 3_600 / 60, rest % 60]
}

/// The proleptic Gregorian date `days` after 1970-01-01, by Howard
/// Hinnant's `civil_from_days`.
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// `text` as a TypeScript string, in the quotes the app's formatter would
/// give it: single ones, unless double ones need fewer escapes.
pub(crate) fn literal(text: &str) -> String {
    let count = |mark: char| text.matches(mark).count();
    let mark = if count('\'') > count('"') { '"' } else { '\'' };
    let mut out = String::from(mark);
    for c in text.chars() {
        if c == mark || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push(mark);
    out
}

/// Whether `text` may be a nav link's.
pub(crate) fn is_label(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
    !text.trim().is_empty() && text.chars().all(plain)
}

/// The TypeScript constant `name`, an array of `items`, as the app's formatter
/// lays it out: on one line when it fits.
pub(crate) fn constant(name: &str, items: impl Iterator<Item = String>) -> String {
    let items: Vec<String> = items.collect();
    let line = format!("export const {name} = [{}] as const;", items.join(", "));
    if line.len() <= TS_WIDTH {
        return line;
    }
    let held: String = items.iter().map(|item| format!("    {item},\n")).collect();
    format!("export const {name} = [\n{held}] as const;")
}

/// The TypeScript type `name`, one of the texts `items`, as the app's
/// formatter lays it out: on one line when it fits. It is `never` of none.
pub(crate) fn union(name: &str, items: &[&str]) -> String {
    let held: Vec<String> = items.iter().map(|item| format!("'{item}'")).collect();
    let line = match held.as_slice() {
        [] => format!("type {name} = never;"),
        held => format!("type {name} = {};", held.join(" | ")),
    };
    if line.len() <= TS_WIDTH {
        return line;
    }
    format!("type {name} =\n    | {};", held.join("\n    | "))
}
