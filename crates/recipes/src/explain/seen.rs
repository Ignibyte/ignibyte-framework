//! What the pages were seen to say, for a statement to be sought in.
//!
//! What a commit has is read from git as it was written. What a run saw since is
//! a draft, and a draft may never ship: of it the record keeps marks, digests
//! from which a statement is known again and not read. A digest of a statement
//! alone would call half of it new, so each run of [`RUN`] words has one too.

use std::collections::BTreeSet;
use std::collections::HashSet;

use rustal_wf::digest;

use crate::explain::words;

/// How many words on end are marked. Fewer are easier to guess from a digest,
/// and more let a longer piece of an old sentence pass for a new one.
const RUN: usize = 5;

/// How many words on end are tried for a statement that was cut in pieces.
const LONGEST: usize = 80;

/// How many characters of a digest a mark keeps: 128 bits.
const MARK: usize = 32;

/// What was seen up to a moment.
#[derive(Debug, Default)]
pub(super) struct Seen {
    /// What the commit's pages say, a text for each part.
    texts: Vec<String>,
    /// The marks a record tells since.
    marks: HashSet<String>,
}

/// The mark of `words`, plain and with one space between two.
fn mark(words: &str) -> String {
    let digest = digest(words);
    let hex = digest.strip_prefix("sha256:").unwrap_or(&digest);
    hex.get(..MARK).unwrap_or(hex).to_owned()
}

impl Seen {
    /// What `parts`, those of a commit's pages, say.
    pub(super) fn new<'part>(parts: impl Iterator<Item = &'part Vec<String>>) -> Self {
        Self {
            texts: parts.map(|part| words::joined(part)).collect(),
            marks: HashSet::new(),
        }
    }

    /// Adds `marks`, a record's.
    pub(super) fn add(&mut self, marks: &[String]) {
        self.marks.extend(marks.iter().cloned());
    }

    /// For each of `statements`, which stand in this order, whether it was said:
    /// whole, or as a piece of a statement that stands here still, or in runs of
    /// words that reach over all of it.
    pub(super) fn says(&self, statements: &[String]) -> Vec<bool> {
        let all: Vec<&str> = statements
            .iter()
            .flat_map(|statement| statement.split(' '))
            .collect();
        let runs: Vec<bool> = if statements.iter().all(|one| self.knows(one)) {
            Vec::new()
        } else {
            all.windows(RUN)
                .map(|run| self.knows(&run.join(" ")))
                .collect()
        };
        let mut from = 0_usize;
        let mut out = Vec::new();
        for statement in statements {
            let to = from.saturating_add(statement.split(' ').count());
            // The runs a word is in begin up to `RUN - 1` words before it.
            let is_reached = |word: usize| {
                let first = word.saturating_sub(RUN.saturating_sub(1));
                runs.iter()
                    .skip(first)
                    .take(word.saturating_sub(first).saturating_add(1))
                    .any(|run| *run)
            };
            out.push(
                self.knows(statement)
                    || (from..to).all(is_reached)
                    || self.is_piece(&all, from, to),
            );
            from = to;
        }
        out
    }

    /// Whether `words` were said on end in the commit, or are marked.
    fn knows(&self, words: &str) -> bool {
        self.texts.iter().any(|text| words::says(text, words))
            || (!self.marks.is_empty() && self.marks.contains(&mark(words)))
    }

    /// Whether the words of `all` from `from` to `to` stand in a statement that
    /// was marked whole, its other pieces still beside them.
    fn is_piece(&self, all: &[&str], from: usize, to: usize) -> bool {
        if self.marks.is_empty() {
            return false;
        }
        let first = to.saturating_sub(LONGEST);
        (first..=from).any(|begin| {
            let last = begin.saturating_add(LONGEST).min(all.len());
            (to..=last).any(|end| {
                all.get(begin..end)
                    .is_some_and(|words| self.marks.contains(&mark(&words.join(" "))))
            })
        })
    }

    /// The marks of `part` that are new here: of each statement and each run of
    /// words that was not said. None when it says nothing new.
    pub(super) fn unseen(&self, part: &[String]) -> Option<Vec<String>> {
        if self.says(part).iter().all(|is_said| *is_said) {
            return None;
        }
        let text = words::joined(part);
        let all: Vec<&str> = text.split(' ').collect();
        let runs = all.windows(RUN).map(|run| run.join(" "));
        let new: BTreeSet<String> = part
            .iter()
            .cloned()
            .chain(runs)
            .filter(|words| !self.knows(words))
            .map(|words| mark(&words))
            .collect();
        // In the order of the digests, which says nothing of the text's.
        Some(new.into_iter().collect())
    }
}
