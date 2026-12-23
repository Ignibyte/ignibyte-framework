//! Which files the digest of an app's tree is of, by each rule a record may
//! have been written under.

use crate::area::Area;

/// A rule for which of an app's files its tree counts.
///
/// A record keeps the digest of a tree and not the rule it was taken by, and
/// a record is never written again. So when the rule changes, the one before
/// it stays here, and a run is held to the rule its digest answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counting {
    /// The rule every new digest is taken by: what [`Area::counted`] counts.
    Now,
    /// The rule while a Markdown file at the app's top, such as `LICENSE.md`,
    /// was still counted, but for `README.md` and `GAPS.md`.
    BeforeTopMarkdown,
}

impl Counting {
    /// Every rule, today's first.
    pub const ALL: [Self; 2] = [Self::Now, Self::BeforeTopMarkdown];

    /// Whether the app's file `path` is part of its tree by this rule.
    #[must_use]
    pub fn counts(self, path: &str) -> bool {
        match self {
            Self::Now => Area::of(path).counted(),
            Self::BeforeTopMarkdown => before_top_markdown(path),
        }
    }
}

/// [`Counting::BeforeTopMarkdown`], whole.
// It is history, so it asks nothing of `Area`: a change there must not move it.
fn before_top_markdown(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    if [".gitattributes", ".gitignore"].contains(&name) {
        return true;
    }
    let uncounted = ["docs/", "runs/", "specs/", "vibe/"];
    !["GAPS.md", "README.md"].contains(&path)
        && !uncounted.iter().any(|folder| path.starts_with(folder))
}
