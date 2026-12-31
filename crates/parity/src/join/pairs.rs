//! When two values of two runs are the same.
//!
//! Their words must be. Of their marked places, a random name on one side stands for one on
//! the other, for the whole run; a time is the same moment, or as far from its own case as
//! the other from its own by whole hours, or a pair that was found so before; and the app's
//! own address is what it is. Nothing else may differ.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt::Debug;

use jiff::Timestamp;

use crate::plain::Cut;
use crate::plain::Kept;
use crate::plain::Kind;
use crate::plain::Mark;
use crate::results::Bytes;
use crate::results::Mail;
use crate::results::Ran;
use crate::results::Rows;
use crate::results::Seen;
use crate::trial::effects;

/// The milliseconds of an hour.
const HOUR: i64 = 3_600_000;

/// The names and times that stand for each other in two runs.
#[derive(Debug, Default)]
pub(super) struct Pairs {
    /// Each name of the first run with the second's.
    ours: BTreeMap<String, String>,
    /// Each name of the second run with the first's.
    theirs: BTreeMap<String, String>,
    /// The times that were found to stand for each other.
    times: BTreeSet<(Timestamp, Timestamp)>,
}

/// What was found of one case.
#[derive(Debug, Default)]
pub(super) struct Found {
    /// Where the two differ.
    pub(super) differs: Vec<String>,
    /// What cannot be compared.
    pub(super) unclear: Vec<String>,
    /// Whether each left the same state.
    pub(super) is_same_after: bool,
}

/// Two values while they are compared.
struct Comparing<'pairs> {
    /// What stands for what.
    pairs: &'pairs mut Pairs,
    /// The time of the case, on each side.
    within: [[Timestamp; 2]; 2],
    /// What was found.
    found: Found,
}

/// What two marked places are to each other.
enum Same {
    /// They stand for each other.
    Yes,
    /// They do not.
    No,
    /// It cannot be told.
    Unclear,
}

impl Pairs {
    /// Compares all that was recorded of a case, on both sides.
    pub(super) fn compared(&mut self, one: &Seen, two: &Seen) -> Found {
        let mut comparing = Comparing {
            pairs: self,
            within: [one.within, two.within],
            found: Found::default(),
        };
        comparing.told(one, two);
        let mut nth = 0;
        for (one, two) in one.commands.iter().zip(&two.commands) {
            nth += 1;
            comparing.command(&format!("command {nth}"), one, two);
        }
        comparing.equal(
            "how many commands",
            &one.commands.len(),
            &two.commands.len(),
        );
        // Only what follows is the state the next case begins in.
        let before = comparing.found.differs.len() + comparing.found.unclear.len();
        comparing.effects(one, two);
        let mut found = comparing.found;
        found.is_same_after = found.differs.len() + found.unclear.len() == before;
        found
    }
}

impl Comparing<'_> {
    /// Compares the verdict, the steps, the assertions and the errors.
    fn told(&mut self, one: &Seen, two: &Seen) {
        self.equal("the verdict", &one.verdict, &two.verdict);
        let steps = |seen: &Seen| -> Vec<(String, bool)> {
            let steps = seen.steps.iter();
            steps.map(|step| (step.name.clone(), step.held)).collect()
        };
        self.equal("the steps", &steps(one), &steps(two));
        let counts = [one, two].map(|seen| seen.assertions.len());
        self.equal("how many assertions", &counts[0], &counts[1]);
        for (nth, (one, two)) in one.assertions.iter().zip(&two.assertions).enumerate() {
            let place = format!("assertion {}", nth + 1);
            self.equal(&place, &(&one.step, one.held), &(&two.step, two.held));
            self.words(&place, &one.said, &two.said);
        }
        let first = |seen: &Seen| -> Vec<String> {
            let first = |error: &String| error.lines().next().unwrap_or_default().to_owned();
            seen.errors.iter().map(first).collect()
        };
        let (ours, theirs) = (first(one), first(two));
        self.equal("how many errors", &ours.len(), &theirs.len());
        for (one, two) in ours.iter().zip(&theirs) {
            self.words("an error", one, two);
        }
    }

    /// Compares a command and its mails.
    fn command(&mut self, place: &str, one: &Ran, two: &Ran) {
        self.list(&format!("{place}, its words"), &one.words, &two.words);
        self.equal(&format!("{place}, its input"), &one.input, &two.input);
        self.equal(&format!("{place}, its exit"), &one.exit, &two.exit);
        self.list(&format!("{place}, what it said"), &one.said, &two.said);
        self.list(
            &format!("{place}, what it logged"),
            &one.logged,
            &two.logged,
        );
        let counts = [one.mails.len(), two.mails.len()];
        self.equal(&format!("{place}, its mails"), &counts[0], &counts[1]);
        for (nth, (one, two)) in one.mails.iter().zip(&two.mails).enumerate() {
            self.mail(&format!("{place}, mail {}", nth + 1), one, two);
        }
    }

    /// Compares a mail.
    fn mail(&mut self, place: &str, one: &Mail, two: &Mail) {
        let parts = [
            ("to", &one.to, &two.to),
            ("cc", &one.cc, &two.cc),
            ("bcc", &one.bcc, &two.bcc),
            ("subject", &one.subject, &two.subject),
            ("text", &one.text, &two.text),
        ];
        for (part, one, two) in parts {
            self.kept(&format!("{place}, its {part}"), one, two);
        }
        let counts = [one.attachments, two.attachments];
        self.equal(&format!("{place}, its files"), &counts[0], &counts[1]);
        if counts != [0, 0] {
            // A run keeps how many there are, and nothing of what they hold.
            self.found.unclear.push(format!(
                "{place}, its files cannot be compared: only counted"
            ));
        }
    }

    /// Compares what the case changed.
    fn effects(&mut self, one: &Seen, two: &Seen) {
        let (ours, theirs) = (&one.effects, &two.effects);
        let none = Rows::default();
        let tables: BTreeSet<&String> = ours.tables.keys().chain(theirs.tables.keys()).collect();
        for table in tables {
            let of = |all: &BTreeMap<String, Rows>| all.get(table).cloned();
            let (one, two) = (of(&ours.tables), of(&theirs.tables));
            let (one, two) = (one.as_ref(), two.as_ref());
            let (one, two) = (one.unwrap_or(&none), two.unwrap_or(&none));
            self.columns(&format!("{table}, added"), &one.added, &two.added);
            self.columns(&format!("{table}, removed"), &one.removed, &two.removed);
            self.changes(table, one, two);
        }
        self.equal("how many rows", &ours.counts, &theirs.counts);
        let counted: BTreeSet<&String> = ours.counts.keys().chain(theirs.counts.keys()).collect();
        for table in counted {
            if !effects::ASIDE.iter().any(|(known, _)| known == table) {
                self.found
                    .unclear
                    .push(format!("{table} cannot be compared: only counted"));
            }
        }
        self.equal("the sequences", &ours.sequences, &theirs.sequences);
        // A file's random name is a value of a row, which was compared before.
        let keys = self.keyed("the files", &ours.files, &theirs.files);
        for (key, one, two) in keys {
            let tell = |all: &[Option<Bytes>; 2]| all.clone();
            self.equal(&format!("the file {key}"), &tell(one), &tell(two));
        }
    }

    /// Compares rows, each with all its columns.
    fn columns(
        &mut self,
        place: &str,
        one: &BTreeMap<String, BTreeMap<String, Option<Kept>>>,
        two: &BTreeMap<String, BTreeMap<String, Option<Kept>>>,
    ) {
        for (key, one, two) in self.keyed(place, one, two) {
            let place = format!("{place} {key}");
            for (column, one, two) in self.keyed(&place, one, two) {
                self.maybe(&format!("{place}, {column}"), one.as_ref(), two.as_ref());
            }
        }
    }

    /// Compares the rows of `table` that changed, column by column, before and after.
    fn changes(&mut self, table: &str, one: &Rows, two: &Rows) {
        let place = format!("{table}, changed");
        for (key, one, two) in self.keyed(&place, &one.changed, &two.changed) {
            let place = format!("{place} {key}");
            for (column, one, two) in self.keyed(&place, one, two) {
                for (when, one, two) in [("before", &one[0], &two[0]), ("after", &one[1], &two[1])]
                {
                    let place = format!("{place}, {column} {when}");
                    self.maybe(&place, one.as_ref(), two.as_ref());
                }
            }
        }
    }

    /// The values of `one` and `two` that have the same key, and says which key has no other.
    fn keyed<'all, T>(
        &mut self,
        place: &str,
        one: &'all BTreeMap<String, T>,
        two: &'all BTreeMap<String, T>,
    ) -> Vec<(String, &'all T, &'all T)> {
        let mut left = in_order(two);
        let mut keyed = Vec::new();
        for (key, value) in in_order(one) {
            let at = left.iter().position(|(other, _)| self.is_same(key, other));
            if let Some(at) = at {
                let (_, other) = left.remove(at);
                keyed.push((key.clone(), value, other));
            } else {
                self.found
                    .differs
                    .push(format!("{place}: only the first has {key}"));
            }
        }
        let more = left
            .iter()
            .map(|(key, _)| format!("{place}: only the second has {key}"));
        self.found.differs.extend(more);
        keyed
    }

    /// Compares lists of texts.
    fn list(&mut self, place: &str, one: &[Kept], two: &[Kept]) {
        self.equal(place, &one.len(), &two.len());
        for (one, two) in one.iter().zip(two) {
            self.kept(place, one, two);
        }
    }

    /// Compares two values, either of which may be none.
    fn maybe(&mut self, place: &str, one: Option<&Kept>, two: Option<&Kept>) {
        match (one, two) {
            (Some(one), Some(two)) => self.kept(place, one, two),
            _ => self.equal(place, &one.is_some(), &two.is_some()),
        }
    }

    /// Compares what is not text.
    fn equal<T: PartialEq + Debug>(&mut self, place: &str, one: &T, two: &T) {
        if one != two {
            self.found
                .differs
                .push(format!("{place}: {one:?}, and {two:?}"));
        }
    }

    /// Compares two texts.
    fn words(&mut self, place: &str, one: &str, two: &str) {
        let [one, two] = [one, two].map(|text| Kept::Text(text.to_owned()));
        self.kept(place, &one, &two);
    }

    /// Compares two values.
    fn kept(&mut self, place: &str, one: &Kept, two: &Kept) {
        let same = match (one, two) {
            (Kept::Text(one), Kept::Text(two)) => {
                let (one, two) = (Cut::new(one), Cut::new(two));
                if one.words == two.words {
                    self.marks(&one.marks, &two.marks)
                } else {
                    Same::No
                }
            }
            (Kept::Digest(one), Kept::Digest(two)) => {
                let marks = |all: &[String]| -> Option<Vec<Mark>> {
                    all.iter().map(|text| Mark::whole(text)).collect()
                };
                if one.words != two.words
                    || one.signatures != two.signatures
                    || one.marks.len() != two.marks.len()
                {
                    Same::No
                } else if let (Some(one), Some(two)) = (marks(&one.marks), marks(&two.marks)) {
                    self.marks(&one, &two)
                } else {
                    Same::Unclear
                }
            }
            _ => Same::Unclear,
        };
        match same {
            Same::Yes => {}
            Same::No => {
                self.found
                    .differs
                    .push(format!("{place}: {}, and {}", told(one), told(two)));
            }
            Same::Unclear => {
                let (one, two) = (told(one), told(two));
                self.found
                    .unclear
                    .push(format!("{place} cannot be compared: {one}, and {two}"));
            }
        }
    }

    /// Compares marked places, one by one.
    fn marks(&mut self, one: &[Mark], two: &[Mark]) -> Same {
        if one.len() != two.len() {
            return Same::No;
        }
        let mut all = Same::Yes;
        for (one, two) in one.iter().zip(two) {
            let same = match (one.kind, two.kind) {
                (Kind::Name, Kind::Name) => self.name(&one.text, &two.text),
                (Kind::Own, Kind::Own) => Same::Yes,
                (Kind::Time, Kind::Time) => self.time(one, two),
                _ => Same::No,
            };
            match same {
                Same::Yes => {}
                Same::No => return Same::No,
                Same::Unclear => all = Same::Unclear,
            }
        }
        all
    }

    /// Whether the names stand for each other, as they do from the first time they meet.
    fn name(&mut self, one: &str, two: &str) -> Same {
        let pairs = &mut *self.pairs;
        match (pairs.ours.get(one), pairs.theirs.get(two)) {
            (None, None) => {
                pairs.ours.insert(one.to_owned(), two.to_owned());
                pairs.theirs.insert(two.to_owned(), one.to_owned());
                Same::Yes
            }
            (Some(its), Some(other)) if its == two && other == one => Same::Yes,
            _ => Same::No,
        }
    }

    /// Whether the times stand for each other.
    fn time(&mut self, one: &Mark, two: &Mark) -> Same {
        let (Some(ours), Some(theirs)) = (one.moment(), two.moment()) else {
            return Same::Unclear;
        };
        if ours == theirs || self.pairs.times.contains(&(ours, theirs)) {
            return Same::Yes;
        }
        let [first, second] = self.within;
        match (hours(ours, first), hours(theirs, second)) {
            (Some(one), Some(two)) if one == two => {
                self.pairs.times.insert((ours, theirs));
                Same::Yes
            }
            // Neither is of its case, so nothing says what either should be.
            (None, None) => Same::Unclear,
            _ => Same::No,
        }
    }

    /// Whether two keys are the same, and learns nothing when they are not.
    fn is_same(&mut self, one: &str, two: &str) -> bool {
        let (one, two) = (Cut::new(one), Cut::new(two));
        if one.words != two.words {
            return false;
        }
        let known = (self.pairs.ours.clone(), self.pairs.theirs.clone());
        let is_same = matches!(self.marks(&one.marks, &two.marks), Same::Yes);
        if !is_same {
            (self.pairs.ours, self.pairs.theirs) = known;
        }
        is_same
    }
}

/// How many whole hours `time` is after a moment of `within`, or none.
fn hours(time: Timestamp, within: [Timestamp; 2]) -> Option<i64> {
    let [from, to] = within.map(Timestamp::as_millisecond);
    let time = time.as_millisecond();
    let hours = (time - from).div_euclid(HOUR);
    (time - hours * HOUR <= to).then_some(hours)
}

/// The entries of `all` by their keys, a shorter one first, as numbers are.
fn in_order<T>(all: &BTreeMap<String, T>) -> Vec<(&String, &T)> {
    let mut all: Vec<(&String, &T)> = all.iter().collect();
    all.sort_by_key(|(key, _)| (key.len(), *key));
    all
}

/// `kept` as a report tells it.
fn told(kept: &Kept) -> String {
    match kept {
        Kept::Text(text) => format!("`{text}`"),
        Kept::Digest(one) => format!("{} with {:?}", one.words, one.marks),
        Kept::Withheld(one) => format!("withheld ({})", one.withheld),
    }
}
