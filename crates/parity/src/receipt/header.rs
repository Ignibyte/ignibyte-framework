//! What a feature's gate says before its first lane: whose delivery it is of, and the cases
//! that its change affects. `bin/delivery.py` prints it for such a gate, and for no other.

use std::collections::BTreeSet;

use crate::error::Error;
use crate::receipt;

/// What each line of it begins with.
pub(super) const MARK: &str = "delivery: ";

/// What a line that names a case has after [`MARK`].
const CASE: &str = "affected: ";

/// What stands in the place of a case where there is none.
const NONE: &str = "none";

/// The header of a feature's gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The delivery's tickets, in the words of the receipt.
    pub tickets: String,
    /// The section of the roadmap it is of.
    pub section: String,
    /// The lines that name a case, in their order.
    told: Vec<String>,
}

impl Header {
    /// Takes the line `told`, whose [`MARK`] is off, into `header`: the first line begins
    /// one, and each other names a case.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when a second gate begins there, or the line has not its form.
    pub(super) fn take(header: &mut Option<Self>, told: &str) -> Result<(), Error> {
        match (header.as_mut(), told.strip_prefix(CASE)) {
            (None, None) => *header = Some(Self::begun(told)?),
            (Some(header), Some(case)) => header.told.push(case.to_owned()),
            (Some(_), None) => {
                return receipt::refused(&format!(
                    "`{MARK}{told}` begins a second delivery: a receipt is of one gate"
                ));
            }
            (None, Some(_)) => {
                return receipt::refused(&format!(
                    "`{MARK}{told}` stands before the line that says whose delivery it is"
                ));
            }
        }
        Ok(())
    }

    /// The header whose first line is `told`.
    fn begun(told: &str) -> Result<Self, Error> {
        let named = told.strip_suffix(", a feature gate");
        if let Some((tickets, section)) = named.and_then(|named| named.rsplit_once(" of "))
            && receipt::sealed::is_section(section)
            && receipt::sealed::numbers(tickets).is_some()
        {
            return Ok(Self {
                tickets: tickets.to_owned(),
                section: section.to_owned(),
                told: Vec::new(),
            });
        }
        receipt::refused(&format!("`{MARK}{told}` does not say whose delivery it is"))
    }

    /// The affected cases, in their order.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when no line tells them, when one is empty or told twice, and when
    /// `none` stands beside a case.
    pub(super) fn cases(&self) -> Result<&[String], Error> {
        if matches!(self.told.as_slice(), [one] if one == NONE) {
            return Ok(&[]);
        }
        let once: BTreeSet<&String> = self.told.iter().collect();
        let is_odd = |case: &&String| case.trim().is_empty() || *case == NONE;
        if once.is_empty()
            || once.len() != self.told.len()
            || self.told.iter().any(|case| is_odd(&case))
        {
            return receipt::refused(
                "the log's `delivery: affected:` lines do not name each case once, or say `none` alone",
            );
        }
        Ok(&self.told)
    }
}
