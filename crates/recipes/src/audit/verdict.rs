//! The verdict on what a browser saw of an app's pages: each answer held to what
//! was due, and each page that opened to its layout and the rules it breaks.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use super::Asked;
use super::Due;
use super::Round;
use super::Seen;
use super::Sight;
use super::Theme;
use super::Visit;
use super::Who;

/// The layout whose pages are drawn as a guest's, whoever opens them.
const PUBLIC: &str = "public";

/// Whose a page is that is no user's.
const GUEST: &str = "guest";

/// The faults found, each told once.
#[derive(Default)]
struct Told {
    /// Those of no one page.
    lines: Vec<String>,
    /// Those of a page, with who met it, and in which themes.
    faults: Vec<Fault>,
}

/// A fault of a page.
struct Fault {
    /// The page.
    page: String,
    /// What is wrong.
    said: String,
    /// Who met it; the themes are none where a page is opened in one alone.
    met: Vec<(Who, Vec<Theme>)>,
}

impl Told {
    /// Tells `line`, unless it was.
    fn line(&mut self, line: String) {
        if !self.lines.contains(&line) {
            self.lines.push(line);
        }
    }

    /// Tells that `visit` met what is `said`, in `theme` when it is opened in both.
    fn fault(&mut self, visit: &Visit, theme: Option<Theme>, said: String) {
        let known = self
            .faults
            .iter()
            .position(|one| one.page == visit.page && one.said == said);
        let at = known.unwrap_or_else(|| {
            self.faults.push(Fault {
                page: visit.page.clone(),
                said,
                met: Vec::new(),
            });
            self.faults.len() - 1
        });
        let Some(fault) = self.faults.get_mut(at) else {
            return;
        };
        match fault.met.iter_mut().find(|(who, _)| *who == visit.who) {
            Some((_, themes)) => themes.extend(theme),
            None => fault
                .met
                .push((visit.who.clone(), theme.into_iter().collect())),
        }
    }

    /// Every line, a fault that differs in its themes a line for each.
    fn into_lines(self) -> Vec<String> {
        let mut out = self.lines;
        for Fault { page, said, met } in self.faults {
            let mut alike: Vec<(Vec<Theme>, Vec<String>)> = Vec::new();
            for (who, themes) in met {
                match alike.iter_mut().find(|(held, _)| *held == themes) {
                    Some((_, identities)) => identities.push(who.to_string()),
                    None => alike.push((themes, vec![who.to_string()])),
                }
            }
            out.extend(alike.into_iter().map(|(themes, identities)| {
                let identities = identities.join(", ");
                if themes.is_empty() {
                    return format!("{page} as {identities}: {said}");
                }
                let themes: Vec<String> = themes.iter().map(ToString::to_string).collect();
                format!("{page} as {identities} ({}): {said}", themes.join(" and "))
            }));
        }
        out
    }
}

/// Each way what was `seen` is not what was `asked`, a line each; none when every
/// round was run and each identity was given what it is due at every page. `seen` has
/// what each round saw, in the order of `asked`.
#[must_use]
pub fn judge(asked: &Asked, seen: &[Seen]) -> Vec<String> {
    let mut told = Told::default();
    unasked(asked, &mut told);
    for (nth, round) in asked.rounds.iter().enumerate() {
        match seen.get(nth) {
            None => told.line(format!("the round of {}: it was not run", round.who)),
            Some(seen) if seen.who != round.who => told.line(format!(
                "the round of {}: what was seen is of the round of {}",
                round.who, seen.who
            )),
            Some(seen) => Judged {
                round,
                seen,
                layouts: &asked.layouts,
            }
            .tell(&asked.identities, &mut told),
        }
    }
    told.into_lines()
}

/// Tells each page and identity of `asked` that has not one expectation.
fn unasked(asked: &Asked, told: &mut Told) {
    for (page, path) in &asked.pages {
        for who in &asked.identities {
            let visits = asked.rounds.iter().flat_map(|round| &round.visits);
            let count = visits
                .filter(|one| one.page == *page && one.path == *path && one.who == *who)
                .count();
            if count != 1 {
                told.line(format!(
                    "{page} as {who}: `{path}` was to be opened once, and is asked for {count} times"
                ));
            }
        }
    }
}

/// A round, with what was seen in it.
struct Judged<'round> {
    /// What was asked.
    round: &'round Round,
    /// What was seen.
    seen: &'round Seen,
    /// The regions of each layout.
    layouts: &'round BTreeMap<String, Vec<String>>,
}

impl Judged<'_> {
    /// Tells each fault of the round, in an app with these identities.
    fn tell(&self, identities: &[Who], told: &mut Told) {
        self.users(identities, told);
        let unmade = self.unmade(told);
        for visit in &self.round.visits {
            let made = |key: &&String| {
                !unmade.contains(key.as_str()) && self.round.rows.iter().any(|row| row.key == **key)
            };
            if let Some(key) = visit.row.as_ref().filter(|key| !made(key)) {
                let table = table(key);
                let said = format!("not opened, for want of a row of `{table}`");
                told.fault(visit, None, said);
                continue;
            }
            let is_opened = matches!(visit.due, Due::Opened { .. });
            for theme in visit.themes() {
                let faults = self.sight(visit, *theme).map_or_else(
                    || vec!["it was not opened".to_owned()],
                    |sight| self.faults(visit, sight),
                );
                for said in faults {
                    told.fault(visit, is_opened.then_some(*theme), said);
                }
            }
        }
    }

    /// Tells each identity that was not signed in, and each two that were one user: whose a
    /// page is would then say nothing.
    fn users(&self, identities: &[Who], told: &mut Told) {
        let round = &self.round.who;
        let mut ids: BTreeMap<&str, &Who> = BTreeMap::new();
        for who in identities.iter().filter(|who| **who != Who::Guest) {
            let id = self.id(who).filter(|id| !id.is_empty() && *id != GUEST);
            let Some(id) = id else {
                told.line(format!("the round of {round}: {who} was not signed in"));
                continue;
            };
            if let Some(other) = ids.insert(id, who) {
                told.line(format!(
                    "the round of {round}: {other} and {who} are both the user {id}"
                ));
            }
        }
    }

    /// The id of the user who is `who` in this round.
    fn id(&self, who: &Who) -> Option<&str> {
        let user = self.seen.users.iter().find(|user| user.who == *who)?;
        Some(&user.id)
    }

    /// The rows there are none of, each told with why.
    fn unmade(&self, told: &mut Told) -> BTreeSet<&str> {
        let mut unmade = BTreeSet::new();
        for row in &self.round.rows {
            if let Some(key) = row.needs.iter().find(|one| unmade.contains(one.as_str())) {
                told.line(format!(
                    "`{}`: no example row was made, for want of a row of `{}`",
                    row.table,
                    table(key)
                ));
                unmade.insert(row.key.as_str());
                continue;
            }
            let refused = match self.seen.rows.iter().find(|made| made.key == row.key) {
                Some(made) if made.refused.is_empty() => continue,
                Some(made) => made.refused.join("; "),
                None => "it was not tried".to_owned(),
            };
            told.line(match &row.form {
                Some(form) => format!(
                    "`{}`: the form at `{form}` made no example row: {refused}; give the field an \
                     `example` it takes, in `{}`",
                    row.table, row.spec
                ),
                None => format!(
                    "`{}`: `{}`, the `example` of `{}`, gave no row to open: {refused}",
                    row.table,
                    row.command.join(" "),
                    row.spec
                ),
            });
            unmade.insert(row.key.as_str());
        }
        unmade
    }

    /// What was seen of `visit` in `theme`.
    fn sight(&self, visit: &Visit, theme: Theme) -> Option<&Sight> {
        self.seen.visits.iter().find(|sight| {
            sight.page == visit.page
                && sight.asked == visit.path
                && sight.who == visit.who
                && sight.theme == theme
        })
    }

    /// What is wrong with `sight`, which is of `visit`.
    fn faults(&self, visit: &Visit, sight: &Sight) -> Vec<String> {
        if let Some(wrong) = self.wrong(visit, sight) {
            // What came is another page, and is judged as itself or not at all.
            return vec![wrong];
        }
        if !matches!(visit.due, Due::Opened { .. }) {
            return self.unshown(visit, sight).into_iter().collect();
        }
        let mut out: Vec<String> = sight
            .thrown
            .iter()
            .map(|thrown| format!("an error no one caught: {thrown}"))
            .collect();
        out.extend(miscounted(&sight.layout, &sight.regions, self.layouts));
        out.extend(sight.violations.iter().map(|one| {
            let measured = one
                .measured
                .as_ref()
                .map(|measured| format!(" ({measured})"))
                .unwrap_or_default();
            format!("[{}] {}: {}{measured}", one.rule, one.help, one.element)
        }));
        out
    }

    /// How the answer `sight` is another than `visit` is due: opened at another address
    /// than its row's, sent on or not, of another status or page, or drawn for another.
    fn wrong(&self, visit: &Visit, sight: &Sight) -> Option<String> {
        if !is_at(visit, sight) {
            let of = sight
                .row
                .as_ref()
                .map_or_else(|| "no row".to_owned(), |row| format!("the row {}", row.id));
            return Some(format!(
                "`{}` was opened, on {of}, which is not the address of the row made for it",
                sight.path
            ));
        }
        let (status, page) = match &visit.due {
            Due::Opened { status } => (*status, &visit.page),
            Due::Refused { page } => (403, page),
            Due::Sent { page, .. } => (200, page),
        };
        let is_sent_right = match (&visit.due, sight.redirects.as_slice()) {
            (Due::Sent { to, .. }, [hop]) => {
                (300..400).contains(&hop.status) && hop.to == *to && sight.at == *to
            }
            (Due::Opened { .. } | Due::Refused { .. }, []) => true,
            _ => false,
        };
        if !is_sent_right || sight.status != status || sight.opened.as_ref() != Some(page) {
            let due = match &visit.due {
                Due::Opened { .. } => format!("{status} with the page `{page}`"),
                other => other.to_string(),
            };
            return Some(format!("`{}` {}, not {due}", sight.path, came(sight)));
        }
        let whose = if visit.who == Who::Guest || sight.layout == PUBLIC {
            GUEST
        } else {
            self.id(&visit.who).unwrap_or_default()
        };
        (sight.whose != whose).then(|| {
            format!(
                "`{}` was drawn for {}, not for {}, who opened it",
                sight.path,
                named(&sight.whose),
                named(whose)
            )
        })
    }

    /// Why the answer `sight` shows nothing, right as it is: the page did not open at the
    /// same address, on the same row, for the one whose round it is. A refusal comes before
    /// the row is read, so an address with nothing at it gives one too.
    fn unshown(&self, visit: &Visit, sight: &Sight) -> Option<String> {
        let own = self.round.visits.iter().find(|one| {
            one.who == self.round.who
                && one.page == visit.page
                && one.path == visit.path
                && one.row == visit.row
                && one.due == (Due::Opened { status: 200 })
        });
        let is_shown = own.is_some_and(|own| {
            own.themes().iter().all(|theme| {
                self.sight(own, *theme).is_some_and(|held| {
                    held.path == sight.path
                        && held.row == sight.row
                        && self.wrong(own, held).is_none()
                })
            })
        });
        (!is_shown).then(|| {
            format!(
                "`{}` {}, which shows nothing: the page did not open there, on that row, for {}, \
                 whom it is for",
                sight.path,
                came(sight),
                self.round.who
            )
        })
    }
}

/// The table of the row whose key is `key`.
fn table(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// Whether `sight` is of the address `visit` asks for, on the row it asks for.
fn is_at(visit: &Visit, sight: &Sight) -> bool {
    let is_row = sight.row.as_ref().map(|row| &row.key) == visit.row.as_ref();
    let is_path = match (&sight.row, visit.path.split_once('{')) {
        // Only the app may sign a link, so what follows is its own.
        (_, Some((start, _))) if visit.mailed => sight.path.starts_with(start),
        (Some(row), Some((start, rest))) => {
            let end = rest.split_once('}').map_or("", |(_, end)| end);
            sight.path == format!("{start}{}{end}", row.id)
        }
        _ => sight.path == visit.path,
    };
    is_row && is_path
}

/// What came, by `sight`.
fn came(sight: &Sight) -> String {
    let page = sight
        .opened
        .as_ref()
        .map_or_else(|| "no page".to_owned(), |page| format!("the page `{page}`"));
    let status = sight.status;
    if sight.redirects.is_empty() {
        return format!("answered {status} with {page}");
    }
    let hops: Vec<String> = sight
        .redirects
        .iter()
        .map(|hop| format!("`{}` ({})", hop.to, hop.status))
        .collect();
    format!(
        "sent them to {}, and `{}` answered {status} with {page}",
        hops.join(" and "),
        sight.at
    )
}

/// The one a page says it is of.
fn named(whose: &str) -> String {
    match whose {
        "" => "no one it names".to_owned(),
        GUEST => "a guest".to_owned(),
        id => format!("the user {id}"),
    }
}

/// What is wrong with the `regions` of a page that stands in `layout`.
fn miscounted(
    layout: &str,
    regions: &[String],
    layouts: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    let name = format!("the layout `{layout}`");
    let Some(held) = layouts.get(layout) else {
        return vec![format!("it stands in {name}, which the app has not")];
    };
    let mut out = Vec::new();
    for name in held {
        let count = regions.iter().filter(|one| *one == name).count();
        if count == 0 {
            out.push(format!("the region `{name}` is missing"));
        } else if count > 1 {
            out.push(format!("the region `{name}` is there {count} times"));
        }
    }
    let strange: BTreeSet<&String> = regions
        .iter()
        .filter(|one| !held.iter().any(|region| region == *one))
        .collect();
    out.extend(strange.iter().map(|one| {
        if one.is_empty() {
            return "a region has no name".to_owned();
        }
        let names: Vec<String> = held.iter().map(|region| format!("`{region}`")).collect();
        format!(
            "`{one}` is no region of {name}; it has {}",
            names.join(", ")
        )
    }));
    out
}
