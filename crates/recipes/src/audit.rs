//! `ignibyte audit`: each page of the app's surface, opened in a browser as a
//! guest, as a user with no role and as one of each role. Who may open it is given
//! it, in light and in dark, and it is held to WCAG 2.1 A and AA and to its layout's
//! regions; who may not is refused it, or sent where the app says.
//!
//! Each identity has a round of its own, on the scenarios' database emptied anew, so
//! that a row is its own and the same values make one each time.
//!
//! The browser's program is in this binary and is written into the app's
//! `target/audit/` afresh on every run, so an app has no file that turns a rule
//! off. It measures; [`judge`] judges.

mod due;
mod verdict;

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Display;
use std::fmt::Formatter;
use std::fs;
use std::path::Path;

use rustal_wf::Tried;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value as Json;

use self::due::App;
use self::due::holds;
use crate::engine;
use crate::entity;
use crate::entity::Field;
use crate::entity::Spec;
use crate::entity::Type;
use crate::error::Error;
use crate::library;
use crate::members;
use crate::page;
use crate::rules;
use crate::scenarios;
use crate::scenarios::Ran;
use crate::tool;
use crate::wiki;

pub use self::due::Due;
pub use self::due::Expected;
pub use self::due::Who;
pub use self::due::expected;
pub use self::verdict::judge;

/// Where the program runs. It is cargo's folder, which git ignores.
const FOLDER: &str = "target/audit";

/// The program.
const PROGRAM: &str = include_str!("audit/audit.ts");

/// The page an error is answered with, which no route opens.
const ERROR: &str = "error";

/// The shell's page of the signed-in user, which says whose it is.
const ACCOUNT: &str = "account";

/// An address no app has, which that page answers.
const NOWHERE: &str = "/no-page-of-this-app";

/// The pages an error is answered with on a page of a layout, by that layout: each is
/// opened at a row there is not, of such a page.
const ERRORS: [(&str, &str); 2] = [("error-public", "Public"), ("error-print", "Print")];

/// What stands for the parameter of a row there is not.
const NO_ROW: &str = "0";

/// What the browser is asked to open, and what its pages are held to.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Asked {
    /// The app's identities.
    pub identities: Vec<Who>,
    /// Each page a route opens, with that route's path: each identity is to open each
    /// of them once.
    pub pages: Vec<(String, String)>,
    /// The round of each identity.
    pub rounds: Vec<Round>,
    /// The regions of each layout, by its name.
    pub layouts: BTreeMap<String, Vec<String>>,
    /// The address whose page says whose it is, which each user is read from; empty when
    /// no page is a signed-in user's home.
    #[serde(default)]
    pub home: String,
}

/// What is opened on one database: each page its identity may open, and each such page
/// again as those it is not for.
#[derive(Debug, Deserialize, Serialize)]
pub struct Round {
    /// Whose it is.
    pub who: Who,
    /// The rows the pages with a parameter are opened on, in the order they
    /// are made.
    pub rows: Vec<Row>,
    /// Each page to open, in order.
    pub visits: Vec<Visit>,
}

/// A row to make, by the form of its crud or by a command of the app's.
#[derive(Debug, Deserialize, Serialize)]
pub struct Row {
    /// What names it in its round: who makes it, and its table.
    pub key: String,
    /// Its table.
    pub table: String,
    /// The entity's spec, which says what it is made of.
    pub spec: String,
    /// The address of the form; none when the command makes it.
    pub form: Option<String>,
    /// The command and its arguments.
    pub command: Vec<String>,
    /// What each control is given.
    pub values: Vec<Value>,
    /// The keys of the rows it needs first.
    pub needs: Vec<String>,
    /// Who makes it.
    pub who: Who,
    /// The fields whose value its page shows, which a page's parameter is.
    #[serde(default)]
    pub keys: Vec<String>,
}

/// What a control of a form is given.
#[derive(Debug, Deserialize, Serialize)]
pub struct Value {
    /// The field.
    pub name: String,
    /// How it is given.
    pub kind: Control,
    /// What it is given; empty for [`Control::First`].
    #[serde(rename = "value")]
    pub text: String,
}

/// How a control takes its value.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Control {
    /// It is typed.
    Text,
    /// It is ticked, or not.
    Tick,
    /// It is chosen from a list.
    Choice,
    /// The first of the list is chosen: which rows there are is not known.
    First,
    /// The row whose key is its text is typed by its id, `#12`.
    Found,
}

/// A page to open.
#[derive(Debug, Deserialize, Serialize)]
pub struct Visit {
    /// Its name.
    pub page: String,
    /// Its address, with its parameter.
    pub path: String,
    /// Who opens it.
    pub who: Who,
    /// The key of the row that stands in for the parameter.
    pub row: Option<String>,
    /// The field of that row the parameter is; its id when none.
    #[serde(default)]
    pub key: Option<String>,
    /// What they are due.
    pub due: Due,
    /// Whether its address is the last link to it that a mail held, which the
    /// queue's worker sends: a link only the app may sign.
    #[serde(default)]
    pub mailed: bool,
}

impl Visit {
    /// The themes it is opened in: both when the page is due, and one when a refusal is,
    /// whose page is judged as itself.
    fn themes(&self) -> &'static [Theme] {
        if matches!(self.due, Due::Opened { .. }) {
            &Theme::ALL
        } else {
            &[Theme::Light]
        }
    }
}

/// What the browser saw in one round.
#[derive(Debug, Deserialize)]
pub struct Seen {
    /// Whose round it was.
    pub who: Who,
    /// Each user who was signed in.
    pub users: Vec<User>,
    /// How each row went.
    pub rows: Vec<Made>,
    /// Each page, in each theme.
    pub visits: Vec<Sight>,
}

/// A user of a round.
#[derive(Debug, Deserialize)]
pub struct User {
    /// Who they are.
    pub who: Who,
    /// Their id, as their pages name it.
    pub id: String,
}

/// How making a row went.
#[derive(Debug, Deserialize)]
pub struct Made {
    /// Its key.
    pub key: String,
    /// Why it was refused; nothing when it was made.
    pub refused: Vec<String>,
}

/// A page as the browser drew it.
#[derive(Debug, Deserialize)]
pub struct Sight {
    /// The page that was asked for.
    pub page: String,
    /// The path that was asked for, with its parameter.
    pub asked: String,
    /// Who opened it.
    pub who: Who,
    /// The address that was opened.
    pub path: String,
    /// The row it was opened on.
    pub row: Option<On>,
    /// Each redirect on the way, in order.
    pub redirects: Vec<Hop>,
    /// The address that answered last.
    pub at: String,
    /// How it was drawn.
    pub theme: Theme,
    /// The status it was answered with, by the last address.
    pub status: u16,
    /// The page that came; none when the answer was no page.
    pub opened: Option<String>,
    /// The layout it stands in, by its name.
    pub layout: String,
    /// Whose it says it is: a user's id, or `guest`.
    pub whose: String,
    /// Each region in the document, as often as it is there.
    pub regions: Vec<String>,
    /// Each error no one caught.
    pub thrown: Vec<String>,
    /// Each element a rule was broken by.
    pub violations: Vec<Violation>,
}

/// The row a page was opened on.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct On {
    /// Its key.
    pub key: String,
    /// What stood for the parameter: its id, or the value of its field.
    pub id: String,
}

/// A redirect.
#[derive(Debug, Deserialize)]
pub struct Hop {
    /// Its status.
    pub status: u16,
    /// Its `Location`, on this server.
    pub to: String,
}

/// How a page is drawn.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// For a light system.
    Light,
    /// For a dark one.
    Dark,
}

/// An element that breaks a rule.
#[derive(Debug, Deserialize)]
pub struct Violation {
    /// The rule, by axe's name for it.
    pub rule: String,
    /// What the rule asks.
    pub help: String,
    /// The element, as a selector.
    pub element: String,
    /// What was measured, of a contrast.
    pub measured: Option<String>,
}

impl Theme {
    /// Both.
    const ALL: [Self; 2] = [Self::Light, Self::Dark];
}

impl Display for Theme {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Light => "light",
            Self::Dark => "dark",
        })
    }
}

/// `ignibyte audit`: builds the app at `root`, and in a round for each identity empties
/// and migrates the scenarios' database, and opens each page of the surface on it.
///
/// # Errors
///
/// [`Error::Audit`] with each fault, a page that cannot be opened among them,
/// and what [`scenarios::ready`], [`scenarios::Ready::renewed`] and [`tool::run`] return.
pub(crate) fn run(root: &Path) -> Result<Vec<String>, Error> {
    observed(root)?.told()
}

/// [`run`], with each page as each identity by a name of its own. A fault may be of what
/// several visits share, so a red audit tells none of them as held: it is red as one.
///
/// # Errors
///
/// What [`run`] returns, but for the faults of its pages.
pub(crate) fn observed(root: &Path) -> Result<Ran, Error> {
    let (asked, mut faults) = asked(root)?;
    let mut ready = scenarios::ready(root)?;
    let home = root.join(FOLDER);
    if home.exists() {
        fs::remove_dir_all(&home).map_err(Error::io(format!("empty {FOLDER}")))?;
    }
    fs::create_dir_all(&home).map_err(Error::io(format!("make {FOLDER}")))?;
    let asking = serde_json::to_string_pretty(&asked)
        .map_err(|error| Error::Refused(format!("the pages cannot be written down: {error}")))?;
    for (file, text) in [
        ("app.ts", scenarios::APP),
        ("audit.ts", PROGRAM),
        ("asked.json", asking.as_str()),
    ] {
        fs::write(home.join(file), text).map_err(Error::io(format!("write {FOLDER}/{file}")))?;
    }
    let program = format!("{FOLDER}/audit.ts");
    let mut seen: Vec<Seen> = Vec::new();
    for nth in 0..asked.rounds.len() {
        if nth > 0 {
            ready = ready.renewed(root)?;
        }
        let round = nth.to_string();
        tool::run(root, "node", &[&program, &round], &ready.environment())?;
        let file = format!("{FOLDER}/seen-{nth}.json");
        let text = engine::read(&root.join(&file))?.unwrap_or_default();
        let one = serde_json::from_str(&text)
            .map_err(|error| Error::Refused(format!("`{file}` cannot be read: {error}")))?;
        seen.push(one);
    }
    faults.extend(judge(&asked, &seen));
    Ok(if faults.is_empty() {
        Ran {
            lines: told(&asked),
            tried: tried(&asked),
            failure: None,
        }
    } else {
        Ran {
            lines: Vec::new(),
            tried: Vec::new(),
            failure: Some(Error::Audit(faults)),
        }
    })
}

/// Each visit of `asked`, which all held, as `audit:<who>:<page>:<path>`.
fn tried(asked: &Asked) -> Vec<Tried> {
    let visits = asked.rounds.iter().flat_map(|round| &round.visits);
    let names: BTreeSet<String> = visits
        .map(|one| {
            let who = String::from(one.who.clone());
            format!("audit:{who}:{}:{}", one.page, one.path)
        })
        .collect();
    let tried = names.into_iter().map(|name| Tried {
        name,
        held: true,
        source: None,
        steps: Vec::new(),
    });
    tried.collect()
}

/// What was shown of each page of `asked`, when nothing was wrong, and how much it was.
fn told(asked: &Asked) -> Vec<String> {
    let mut pages: Vec<(&str, &str)> = Vec::new();
    let (mut opened, mut refused, mut sent) = (0_usize, 0_usize, 0_usize);
    let visits: Vec<&Visit> = asked.rounds.iter().flat_map(|one| &one.visits).collect();
    for visit in &visits {
        let named = (visit.page.as_str(), visit.path.as_str());
        if !pages.contains(&named) {
            pages.push(named);
        }
        let count = match visit.due {
            Due::Opened { .. } => &mut opened,
            Due::Refused { .. } => &mut refused,
            Due::Sent { .. } => &mut sent,
        };
        *count += 1;
    }
    let mut out = Vec::new();
    for (page, path) in &pages {
        let mut ways: Vec<(String, Vec<String>)> = Vec::new();
        for visit in &visits {
            if visit.page != *page || visit.path != *path {
                continue;
            }
            let way = match &visit.due {
                Due::Opened { .. } => "opened as".to_owned(),
                Due::Refused { .. } => "refused with 403 to".to_owned(),
                Due::Sent { to, .. } => format!("led to `{to}` for"),
            };
            match ways.iter_mut().find(|(held, _)| *held == way) {
                Some((_, identities)) => identities.push(visit.who.to_string()),
                None => ways.push((way, vec![visit.who.to_string()])),
            }
        }
        let ways: Vec<String> = ways
            .iter()
            .map(|(way, identities)| format!("{way} {}", identities.join(", ")))
            .collect();
        out.push(format!("{page}: `{path}`, {}", ways.join("; ")));
    }
    let identities: Vec<String> = asked.identities.iter().map(ToString::to_string).collect();
    out.push(format!(
        "ignibyte audit: {} pages as {}: opened {opened} times, light and dark, with no violation \
         of WCAG 2.1 A or AA and each region in its place; refused {refused} times; sent on {sent} \
         times",
        pages.len(),
        identities.join(", ")
    ));
    out
}

/// What the app's rows are made from.
struct Rows<'app> {
    /// The app's surface and identities.
    app: &'app App,
    /// Each route that is opened with GET, for a page.
    routes: Vec<&'app Json>,
    /// Each entity's spec, with its path.
    specs: &'app [(String, Spec)],
    /// Each page about one row.
    rowed: &'app [page::Rowed],
    /// Each members page, by its table, with its spec's path.
    members: &'app [(String, String)],
}

/// What the browser is asked of the app at `root`, and each page it cannot
/// be asked of.
///
/// # Errors
///
/// What [`App::read`], [`App::expected`] and [`layouts`] return.
fn asked(root: &Path) -> Result<(Asked, Vec<String>), Error> {
    let app = App::read(root)?;
    let expected = app.expected()?;
    let (specs, rowed) = (entity::specs(root)?, page::rowed(root)?);
    let members = page::members(root)?;
    let routes = app.lines.iter().filter(|line| {
        wiki::text(line, "kind") == Some("route")
            && holds(line, "methods", |method| method == "GET")
            // A route of a field's files gives back a file, and one of a reference's
            // choices a list of them: neither is a page.
            && wiki::text(line, "files").is_none()
            && wiki::text(line, "choices").is_none()
    });
    let from = Rows {
        app: &app,
        routes: routes.collect(),
        specs: &specs,
        rowed: &rowed,
        members: &members,
    };
    let mut faults = Vec::new();
    let mut rounds = Vec::new();
    for who in &app.identities {
        let mut round = Round {
            who: who.clone(),
            rows: Vec::new(),
            visits: from.errors(who),
        };
        // The page opens for the round's own identity before it is refused to others.
        let mut due: Vec<&Expected> = expected.iter().filter(|one| one.round == *who).collect();
        due.sort_by_key(|one| one.who != *who);
        for one in due {
            let (visit, fault) = from.visit(one, &mut round.rows);
            round.visits.push(visit);
            faults.extend(fault.filter(|fault| !faults.contains(fault)));
        }
        rounds.push(round);
    }
    faults.extend(from.unopened());
    let account = from.route(ACCOUNT).and_then(|line| wiki::text(line, "uri"));
    let home = app.places.home.as_ref().map(|one| one.path.as_str());
    let asked = Asked {
        pages: app.opened(),
        rounds,
        layouts: layouts(root)?,
        home: account.or(home).unwrap_or_default().to_owned(),
        identities: app.identities,
    };
    Ok((asked, faults))
}

impl<'app> Rows<'app> {
    /// The route that opens the page `page`.
    fn route(&self, page: &str) -> Option<&'app Json> {
        let mut routes = self.routes.iter();
        routes
            .find(|line| wiki::text(line, "page") == Some(page))
            .copied()
    }

    /// The row's page by id whose address `path` stands under, as an action's form for anyone
    /// stands under it: `/notices/{id}/ask-about-notice` under `/notices/{id}`.
    fn beneath(&self, path: &str) -> Option<&'app page::Rowed> {
        self.rowed.iter().find(|one| {
            let uri = self
                .route(&one.page)
                .and_then(|line| wiki::text(line, "uri"));
            one.parameter.field.is_none()
                && uri.is_some_and(|uri| {
                    path.strip_prefix(uri)
                        .is_some_and(|rest| rest.starts_with('/'))
                })
        })
    }

    /// The key of the member who stands in for the parameter of `path`, or for the link
    /// that is `mailed`, with that member among `rows`; none when no members page has it.
    fn member(&self, mailed: bool, path: &str, rows: &mut Vec<Row>) -> Option<String> {
        let (table, spec) = self
            .members
            .iter()
            .find(|(table, _)| mailed || path.starts_with(&format!("/{table}/")))?;
        let row = self.made_member(table, spec);
        let key = row.key.clone();
        if !rows.iter().any(|row| row.key == key) {
            rows.push(row);
        }
        Some(key)
    }

    /// A member of the members page at `/{table}`, whose spec is at `spec`, made by
    /// its form as one who may open it: a name, an email, and the first role.
    fn made_member(&self, table: &str, spec: &str) -> Row {
        let who = self
            .route(table)
            .map_or_else(|| self.app.plain(), |line| self.app.opener(line));
        let typed = |name: &str, text: &str| Value {
            name: name.to_owned(),
            kind: Control::Text,
            text: text.to_owned(),
        };
        Row {
            key: key(&who, table),
            table: table.to_owned(),
            spec: spec.to_owned(),
            form: Some(format!("/{table}")),
            command: Vec::new(),
            values: vec![
                typed("name", "Example"),
                typed("email", "invited@example.com"),
                Value {
                    name: "role".to_owned(),
                    kind: Control::First,
                    text: String::new(),
                },
            ],
            needs: Vec::new(),
            who,
            keys: Vec::new(),
        }
    }

    /// Puts a row of `table` for `who` in `rows`, after each row it refers to, and gives its
    /// key: their own when the entity has an owner, else one of who may write it.
    /// `within` is the keys of the rows that wait for this one.
    ///
    /// # Errors
    ///
    /// Why none can be made, with what to write so that one can.
    fn need(
        &self,
        table: &str,
        who: &Who,
        within: &mut Vec<String>,
        rows: &mut Vec<Row>,
    ) -> Result<String, String> {
        let Some((path, spec)) = self.specs.iter().find(|(_, spec)| spec.table == table) else {
            return Err(format!("no entity of the app has the table `{table}`"));
        };
        let opens = self.route(&format!("{table}/create"));
        let form = opens.and_then(|line| wiki::text(line, "uri"));
        // With no form, the row's id is read from its list, by one who may open it.
        let lists = self.route(&format!("{table}/index"));
        let who = if spec.owner.is_some() && *who != Who::Guest {
            who.clone()
        } else {
            opens
                .or(lists)
                .map_or_else(|| self.app.plain(), |line| self.app.opener(line))
        };
        let key = key(&who, table);
        if rows.iter().any(|row| row.key == key) {
            return Ok(key);
        }
        if within.contains(&key) {
            return Err(format!(
                "a row of `{table}` needs another of `{table}` before it, by way of what it refers \
                 to; make one of those references `optional`"
            ));
        }
        let mut row = Row {
            key: key.clone(),
            table: table.to_owned(),
            spec: path.clone(),
            form: form.map(str::to_owned),
            command: Vec::new(),
            values: Vec::new(),
            needs: Vec::new(),
            who: who.clone(),
            keys: Vec::new(),
        };
        if form.is_none() {
            let Some(command) = &spec.example else {
                return Err(format!(
                    "a `{}` has no form to make one by; name a command of the app's that does in \
                     `{path}`: `example = \"<command>\"`",
                    spec.name
                ));
            };
            row.command = command.split_whitespace().map(str::to_owned).collect();
            rows.push(row);
            return Ok(key);
        }
        within.push(key.clone());
        for (name, field) in &spec.fields {
            if spec.owner.as_ref() == Some(name) {
                continue;
            }
            // Whoever makes the row may be one who does not see the field.
            if !field.is_posted() || (spec.is_written_unseen(field) && field.example.is_none()) {
                continue;
            }
            let mut value = given(name, field);
            if field.ty == Type::Reference {
                // A row that may do without another is made without it.
                if field.optional && field.required_if.is_none() {
                    continue;
                }
                let to = field.to.as_deref().unwrap_or_default();
                let target = self.specs.iter().find(|(_, spec)| spec.name == to);
                match target {
                    Some((_, target)) => {
                        let needed = self.need(&target.table, &who, within, rows)?;
                        // A control that searches is given the row made, by its id.
                        if field.searches()
                            && let Some(value) = value.as_mut()
                        {
                            value.text.clone_from(&needed);
                        }
                        row.needs.push(needed);
                    }
                    // A member of the staff: a user of each role signs in before a row is made.
                    None if to == "User" => {}
                    None => return Err(format!("`{to}` is no entity of the app")),
                }
            }
            row.values.extend(value);
        }
        within.pop();
        rows.push(row);
        Ok(key)
    }

    /// The visit of what is `expected`, on a row put in `rows` when its path has a
    /// parameter, and why no row can be made for it.
    fn visit(&self, expected: &Expected, rows: &mut Vec<Row>) -> (Visit, Option<String>) {
        let Expected {
            page,
            path,
            who,
            due,
            round,
        } = expected;
        let mut visit = Visit {
            page: page.clone(),
            path: path.clone(),
            who: who.clone(),
            row: None,
            key: None,
            due: due.clone(),
            // An invitation's page is opened by its link, which a member's row mails.
            mailed: page == members::INVITED,
        };
        let about = self.rowed.iter().find(|one| one.page == *page);
        visit.key = about.and_then(|one| one.parameter.field.clone());
        if let Some(key) = self.member(visit.mailed, path, rows) {
            visit.row = Some(key);
        } else if path.contains('{') {
            let table = table_at(about.or_else(|| self.beneath(path)), path, self.specs);
            let made = self.need(&table, round, &mut Vec::new(), rows);
            let key = match made {
                Ok(key) => key,
                Err(reason) => {
                    visit.row = Some(table);
                    return (
                        visit,
                        Some(format!(
                            "{page}: `{path}` has a parameter and no example, so it is not audited: \
                             {reason}"
                        )),
                    );
                }
            };
            keyed(rows, &key, visit.key.as_deref(), self.specs);
            visit.row = Some(key);
        }
        (visit, None)
    }

    /// The visits of the pages an error is answered with, that are `who`'s to open.
    fn errors(&self, who: &Who) -> Vec<Visit> {
        let missing = |page: &str, path: String| Visit {
            page: page.to_owned(),
            path,
            who: who.clone(),
            row: None,
            key: None,
            due: Due::Opened { status: 404 },
            mailed: false,
        };
        let is_drawn = |page: &str| {
            let mut lines = self.app.lines.iter();
            lines.any(|line| wiki::text(line, "kind") == Some("page") && wiki::name(line) == page)
        };
        let mut out = Vec::new();
        if *who == Who::Guest && is_drawn(ERROR) {
            out.push(missing(ERROR, NOWHERE.to_owned()));
        }
        let drawn = ERRORS.iter().filter(|(page, _)| is_drawn(page));
        for (page, layout) in drawn {
            // An error of a layout no row's page stands in is never drawn.
            let route = self
                .rowed
                .iter()
                .filter(|one| one.layout.as_deref() == Some(*layout))
                .find_map(|one| self.route(&one.page));
            let Some(route) = route else { continue };
            let opener = if signed(route) {
                self.app.opener(route)
            } else {
                Who::Guest
            };
            if opener == *who {
                let path = wiki::text(route, "uri").unwrap_or_default();
                out.push(missing(page, missed(path)));
            }
        }
        out
    }

    /// Each page of the surface that no route opens, and that is no error's.
    fn unopened(&self) -> Vec<String> {
        let pages = self
            .app
            .lines
            .iter()
            .filter(|line| wiki::text(line, "kind") == Some("page"))
            .map(wiki::name);
        pages
            .filter(|page| *page != ERROR && ERRORS.iter().all(|(name, _)| name != page))
            .filter(|page| self.route(page).is_none())
            .map(|page| {
                format!(
                    "{page}: no route of `surface.jsonl` opens it, so it is not audited; give it \
                     one, or remove its spec"
                )
            })
            .collect()
    }
}

/// The table whose row stands in for the parameter of `path`: that of the row `about` names, when
/// the page is a row's own or stands under one (an action's form for anyone, found by `beneath`),
/// else the table its first word names (`/tasks/{id}/edit`).
fn table_at(about: Option<&page::Rowed>, path: &str, specs: &[(String, Spec)]) -> String {
    about.map_or_else(
        || path.split('/').nth(1).unwrap_or_default().to_owned(),
        |one| table_of(&one.parameter.entity, specs),
    )
}

/// What names the row of `table` that `who` makes.
fn key(who: &Who, table: &str) -> String {
    format!("{}/{table}", String::from(who.clone()))
}

/// Whether `route` is for a signed-in user.
fn signed(route: &Json) -> bool {
    holds(route, "middleware", |one| {
        one.ends_with("::middleware::Authenticate")
    })
}

/// `path` with a row there is not in place of its parameter.
fn missed(path: &str) -> String {
    let segments: Vec<&str> = path
        .split('/')
        .map(|segment| {
            if segment.starts_with('{') {
                NO_ROW
            } else {
                segment
            }
        })
        .collect();
    segments.join("/")
}

/// The table of the entity named `entity` in snake case, of `specs`.
fn table_of(entity: &str, specs: &[(String, Spec)]) -> String {
    specs
        .iter()
        .find(|(_, spec)| rules::snake(&spec.name) == entity)
        .map(|(_, spec)| spec.table.clone())
        .unwrap_or_default()
}

/// The row `named` among `rows` made so that a page about one shows it: its field
/// `key` read from its page, and the value its entity's `[public]` keeps to.
fn keyed(rows: &mut [Row], named: &str, key: Option<&str>, specs: &[(String, Spec)]) {
    let Some(row) = rows.iter_mut().find(|row| row.key == named) else {
        return;
    };
    if let Some(key) = key.filter(|key| !row.keys.iter().any(|one| one == key)) {
        row.keys.push(key.to_owned());
    }
    let public = specs
        .iter()
        .find(|(_, spec)| spec.table == row.table)
        .and_then(|(_, spec)| spec.public.as_ref());
    let kept = public.and_then(|one| Some((one.when.as_deref()?, one.is.first()?)));
    if let Some((field, value)) = kept {
        let named = row.values.iter_mut().filter(|given| given.name == field);
        for given in named {
            given.text.clone_from(value);
        }
    }
}

/// What the control of the field `name` is given: its `example`, or a value
/// that fits its type; none for a type no form has.
fn given(name: &str, field: &Field) -> Option<Value> {
    let (kind, fitting) = match field.ty {
        Type::String if field.email => (Control::Text, entity::ADDRESS.to_owned()),
        Type::String => {
            let longest = usize::try_from(field.longest()).unwrap_or(usize::MAX);
            (Control::Text, "Example".chars().take(longest).collect())
        }
        Type::Text => (Control::Text, "An example.".to_owned()),
        // With every digit after the point, nothing but zero is sure to fit.
        Type::Decimal if field.precision == field.scale && field.min.is_none() => {
            (Control::Text, "0".to_owned())
        }
        Type::Int | Type::Bigint | Type::Decimal => (Control::Text, field.least()),
        Type::Bool => (Control::Tick, "true".to_owned()),
        Type::Date => (Control::Text, "2030-01-15".to_owned()),
        Type::Time => (Control::Text, "09:30".to_owned()),
        Type::Datetime => (Control::Text, "2030-01-15T09:30".to_owned()),
        Type::Enum => {
            let first = field.values.iter().flatten().next();
            (Control::Choice, first.cloned().unwrap_or_default())
        }
        Type::Reference if field.searches() => (Control::Found, String::new()),
        Type::Reference => (Control::First, String::new()),
        Type::Json | Type::File | Type::Files => return None,
    };
    let text = field.example.as_ref().map_or(fitting, ToString::to_string);
    Some(Value {
        name: field.column(name),
        kind,
        text,
    })
}

/// The regions of each layout of the app at `root`, from its markup.
///
/// # Errors
///
/// What [`library::shelf`] returns.
fn layouts(root: &Path) -> Result<BTreeMap<String, Vec<String>>, Error> {
    Ok(library::shelf(root)?
        .layouts
        .into_values()
        .map(|part| {
            let name = part.template.rsplit('.').next().unwrap_or_default();
            (name.to_owned(), part.marked)
        })
        .collect())
}
