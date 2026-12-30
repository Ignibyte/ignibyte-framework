//! A number as a spec or a scenario writes it, exact: no float stands between a bound
//! and the value that tries it.

use crate::entity::Field;
use crate::entity::Limit;
use crate::entity::Type;

/// A number: `digits` over ten to the `scale`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Number {
    /// Its digits, with its sign.
    digits: i128,
    /// How many of them are after the point.
    scale: u32,
}

impl Number {
    /// The number `text` is; none when it is none, or too long to be one.
    pub(super) fn read(text: &str) -> Option<Self> {
        let (sign, rest) = match text.strip_prefix('-') {
            Some(rest) => (-1, rest),
            None => (1, text),
        };
        let (whole, part) = rest.split_once('.').unwrap_or((rest, ""));
        let is_number = |text: &str| text.chars().all(|c| c.is_ascii_digit());
        if whole.is_empty() || !is_number(whole) || !is_number(part) || text.ends_with('.') {
            return None;
        }
        let digits: i128 = format!("{whole}{part}").parse().ok()?;
        Some(Self {
            digits: digits.checked_mul(sign)?,
            scale: u32::try_from(part.len()).ok()?,
        })
    }

    /// The digits of it with `scale` after the point.
    fn at(self, scale: u32) -> Option<i128> {
        let more = scale.checked_sub(self.scale)?;
        self.digits.checked_mul(10_i128.checked_pow(more)?)
    }

    /// How it stands to `other`; none when either is too long to say.
    pub(super) fn compared(self, other: Self) -> Option<std::cmp::Ordering> {
        let scale = self.scale.max(other.scale);
        Some(self.at(scale)?.cmp(&other.at(scale)?))
    }

    /// Whether it is `other`.
    pub(super) fn is(self, other: Self) -> bool {
        self.compared(other) == Some(std::cmp::Ordering::Equal)
    }

    /// The number `steps` of the scale `scale` from it, as text.
    fn moved(self, steps: i128, scale: u32) -> Option<String> {
        let scale = scale.max(self.scale);
        let digits = self.at(scale)?.checked_add(steps)?;
        let sign = if digits < 0 { "-" } else { "" };
        let places = usize::try_from(scale).ok()?;
        let least = places.checked_add(1)?;
        let text = format!("{:0>least$}", digits.unsigned_abs());
        let (whole, part) = text.split_at_checked(text.len().checked_sub(places)?)?;
        let point = if part.is_empty() { "" } else { "." };
        Some(format!("{sign}{whole}{point}{part}"))
    }
}

/// Which end of a range a bound is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// The least.
    Min,
    /// The most.
    Max,
}

/// A bound of a field: its value, and the first one past it.
#[derive(Clone, Debug)]
pub(super) struct Bound {
    /// Its key in a spec: `min`.
    pub(super) key: &'static str,
    /// Which end it is.
    pub(super) end: End,
    /// The bound, as its spec has it.
    pub(super) text: String,
    /// The bound.
    pub(super) value: Number,
    /// One step of the field's scale past it.
    pub(super) past: String,
}

impl Bound {
    /// Whether `value` is on the right side of it.
    pub(super) fn holds(&self, value: Number) -> Option<bool> {
        let order = value.compared(self.value)?;
        Some(match self.end {
            End::Min => order.is_ge(),
            End::Max => order.is_le(),
        })
    }
}

/// `limit` as it is typed.
pub(super) fn typed(limit: &Limit) -> String {
    match limit {
        Limit::Number(number) => number.to_string(),
        Limit::Text(text) => text.clone(),
    }
}

/// The bounds of `field` that are numbers; one that moves with the year is none, and
/// so is a text's longest length.
pub(super) fn bounds(field: &Field) -> Vec<Bound> {
    if !matches!(field.ty, Type::Int | Type::Bigint | Type::Decimal) {
        return Vec::new();
    }
    let scale = field.scale.unwrap_or_default();
    let ends = [
        ("min", End::Min, -1, &field.min),
        ("max", End::Max, 1, &field.max),
    ];
    ends.into_iter()
        .filter_map(|(key, end, step, limit)| {
            let text = typed(limit.as_ref()?);
            let value = Number::read(&text)?;
            Some(Bound {
                key,
                end,
                past: value.moved(step, scale)?,
                value,
                text,
            })
        })
        .collect()
}
