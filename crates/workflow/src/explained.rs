//! Which bytes of a file a page's words explain.
//!
//! A page says something in statements. Each is of the moment it was first
//! seen in, and a section is of the moment of the newest of its statements: so
//! it explains the bytes a file had then, and no later ones. The first moment
//! is the commit a run began from. Each later one is an
//! [`Event::Explained`](crate::Event::Explained) of its record.

#[cfg(kani)]
mod proofs;

/// A moment, as it bears on one section and one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment<'said, H> {
    /// For each statement of the section, in one order, whether the pages said
    /// it at this moment.
    pub says: &'said [bool],
    /// What the file held from this moment on; none when it had not changed
    /// since the moment before.
    pub bytes: Option<H>,
}

/// The place in `moments`, the oldest first, of the one a section is of: where
/// the newest of its statements was first seen. None when it says nothing, or
/// something no moment saw.
#[must_use]
pub fn since<H>(moments: &[Moment<'_, H>]) -> Option<usize> {
    let statements = moments.first()?.says.len();
    let mut newest = None;
    for statement in 0..statements {
        let first = moments
            .iter()
            .position(|moment| moment.says.get(statement) == Some(&true))?;
        newest = newest.max(Some(first));
    }
    newest
}

/// What the file held when the section was last given something new to say:
/// the bytes its words explain. None when no moment tells.
#[must_use]
pub fn beside<H: Copy>(moments: &[Moment<'_, H>]) -> Option<H> {
    let since = since(moments)?;
    moments
        .get(..=since)?
        .iter()
        .rev()
        .find_map(|moment| moment.bytes)
}
