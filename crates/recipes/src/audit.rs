//! `ignibyte audit`: each page of the app's surface, opened in a browser in
//! light and in dark, and held to WCAG 2.1 A and AA and to its layout's
//! regions.
//!
//! The browser's program is in this binary and is written into the app's
//! `target/audit/` afresh on every run, so an app has no file that turns a rule
//! off. It measures; [`judge`] judges.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Display;
use std::fmt::Formatter;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value as Json;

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
use crate::surface;
use crate::tool;
use crate::wiki;

/// Where the program runs. It is cargo's folder, which git ignores.
const FOLDER: &str = "target/audit";

/// The program.
const PROGRAM: &str = include_str!("audit/audit.ts");

/// The page an error is answered with, which no route opens.
const ERROR: &str = "error";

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
    /// The rows the pages with a parameter are opened on, in the order they
    /// are made.
    pub rows: Vec<Row>,
    /// Each page to open.
    pub visits: Vec<Visit>,
    /// The regions of each layout, by its name.
    pub layouts: BTreeMap<String, Vec<String>>,
}

/// A row to make, by the form of its crud or by a command of the app's.
#[derive(Debug, Deserialize, Serialize)]
pub struct Row {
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
    /// The tables it needs a row of first.
    pub needs: Vec<String>,
    /// The role of the user who makes it; none when any user may.
    #[serde(default)]
    pub role: Option<String>,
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
    /// The row made of the table its text names is typed by its id, `#12`.
    Found,
}

/// A page to open.
#[derive(Debug, Deserialize, Serialize)]
pub struct Visit {
    /// Its name.
    pub page: String,
    /// Its address, with its parameter.
    pub path: String,
    /// Whether a user opens it, or a guest.
    pub signed_in: bool,
    /// The role of that user; none for a page any user may open.
    #[serde(default)]
    pub role: Option<String>,
    /// The table whose row stands in for the parameter.
    pub row: Option<String>,
    /// The field of that row the parameter is; its id when none.
    #[serde(default)]
    pub key: Option<String>,
    /// The status it is answered with.
    pub status: u16,
    /// Whether its address is the last link to it that a mail held, which the
    /// queue's worker sends: a link only the app may sign.
    #[serde(default)]
    pub mailed: bool,
}

/// What the browser saw.
#[derive(Debug, Default, Deserialize)]
pub struct Seen {
    /// How each row went.
    pub rows: Vec<Made>,
    /// Each page, in each theme.
    pub visits: Vec<Sight>,
}

/// How making a row went.
#[derive(Debug, Deserialize)]
pub struct Made {
    /// Its table.
    pub table: String,
    /// Why it was refused; nothing when it was made.
    pub refused: Vec<String>,
}

/// A page as the browser drew it.
#[derive(Debug, Deserialize)]
pub struct Sight {
    /// The page that was asked for.
    pub page: String,
    /// The address that was opened.
    pub path: String,
    /// How it was drawn.
    pub theme: Theme,
    /// The status it was answered with.
    pub status: u16,
    /// The page that came; none when the answer was no page.
    pub opened: Option<String>,
    /// The layout it stands in, by its name.
    pub layout: String,
    /// Each region in the document, as often as it is there.
    pub regions: Vec<String>,
    /// Each error no one caught.
    pub thrown: Vec<String>,
    /// Each element a rule was broken by.
    pub violations: Vec<Violation>,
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

/// Each way what was `seen` is not what was `asked`, a line each; none when
/// every page was opened, in both themes, with no fault.
#[must_use]
pub fn judge(asked: &Asked, seen: &Seen) -> Vec<String> {
    let mut out = Vec::new();
    let mut unmade = BTreeSet::new();
    for row in &asked.rows {
        if let Some(table) = row.needs.iter().find(|one| unmade.contains(one.as_str())) {
            out.push(format!(
                "`{}`: no example row was made, for want of a row of `{table}`",
                row.table
            ));
            unmade.insert(row.table.as_str());
            continue;
        }
        let refused = match seen.rows.iter().find(|made| made.table == row.table) {
            Some(made) if made.refused.is_empty() => continue,
            Some(made) => made.refused.join("; "),
            None => "it was not tried".to_owned(),
        };
        out.push(match &row.form {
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
        unmade.insert(row.table.as_str());
    }
    for visit in &asked.visits {
        if let Some(table) = visit.row.as_deref().filter(|table| unmade.contains(table)) {
            out.push(format!(
                "{}: not opened, for want of a row of `{table}`",
                visit.page
            ));
            continue;
        }
        // The same fault light and dark is told once.
        let mut told: Vec<(String, Vec<Theme>)> = Vec::new();
        for theme in Theme::ALL {
            let sight = seen
                .visits
                .iter()
                .find(|sight| sight.page == visit.page && sight.theme == theme);
            let faults = sight.map_or_else(
                || vec!["it was not opened".to_owned()],
                |sight| faults(visit, sight, &asked.layouts),
            );
            for fault in faults {
                match told.iter_mut().find(|(held, _)| *held == fault) {
                    Some((_, themes)) => themes.push(theme),
                    None => told.push((fault, vec![theme])),
                }
            }
        }
        out.extend(told.into_iter().map(|(fault, themes)| {
            let themes: Vec<String> = themes.iter().map(ToString::to_string).collect();
            format!("{} ({}): {fault}", visit.page, themes.join(" and "))
        }));
    }
    out
}

/// What is wrong with `sight`, which is of `visit`.
fn faults(visit: &Visit, sight: &Sight, layouts: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let opened = sight.opened.as_deref();
    if sight.status != visit.status || opened != Some(&visit.page) {
        // What came is another page, and is judged as itself or not at all.
        let opened =
            opened.map_or_else(|| "no page".to_owned(), |page| format!("the page `{page}`"));
        return vec![format!(
            "`{}` answered {} with {opened}, not {} with the page `{}`",
            sight.path, sight.status, visit.status, visit.page
        )];
    }
    let mut out: Vec<String> = sight
        .thrown
        .iter()
        .map(|thrown| format!("an error no one caught: {thrown}"))
        .collect();
    out.extend(miscounted(&sight.layout, &sight.regions, layouts));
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

/// `ignibyte audit`: builds the app at `root`, empties and migrates the
/// scenarios' database, and opens each page of the surface on it.
///
/// # Errors
///
/// [`Error::Audit`] with each fault, a page that cannot be opened among them,
/// and what [`scenarios::ready`] and [`tool::run`] return.
pub(crate) fn run(root: &Path) -> Result<Vec<String>, Error> {
    let (asked, mut faults) = asked(root)?;
    let ready = scenarios::ready(root)?;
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
    tool::run(root, "node", &[&program], &ready.environment())?;
    let file = format!("{FOLDER}/seen.json");
    let text = engine::read(&root.join(&file))?.unwrap_or_default();
    let seen: Seen = serde_json::from_str(&text)
        .map_err(|error| Error::Refused(format!("`{file}` cannot be read: {error}")))?;
    faults.extend(judge(&asked, &seen));
    if !faults.is_empty() {
        return Err(Error::Audit(faults));
    }
    let mut lines: Vec<String> = asked
        .visits
        .iter()
        .map(|visit| {
            let who = if visit.signed_in {
                "signed in"
            } else {
                "signed out"
            };
            format!("{}: `{}`, {who}", visit.page, visit.path)
        })
        .collect();
    lines.push(format!(
        "ignibyte audit: {} pages, light and dark, with no violation of WCAG 2.1 A or AA and \
         each region in its place",
        asked.visits.len()
    ));
    Ok(lines)
}

/// What the browser is asked of the app at `root`, and each page it cannot
/// be asked of.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no surface, and what
/// [`layouts`] returns.
fn asked(root: &Path) -> Result<(Asked, Vec<String>), Error> {
    let lines = surface::committed(root)?;
    let specs = entity::specs(root)?;
    let mut asked = Asked {
        layouts: layouts(root)?,
        ..Asked::default()
    };
    let mut faults = Vec::new();
    let of = |kind: &'static str| {
        lines
            .iter()
            .filter(move |line| wiki::text(line, "kind") == Some(kind))
    };
    // A route of a field's files gives back a file, and one of a reference's choices
    // a list of them: neither is a page.
    let routes: Vec<&Json> = of("route")
        .filter(|line| holds(line, "methods", |method| method == "GET"))
        .filter(|line| wiki::text(line, "files").is_none())
        .filter(|line| wiki::text(line, "choices").is_none())
        .collect();
    let rowed = page::rowed(root)?;
    let members = page::members(root)?;
    for page in of("page").map(wiki::name) {
        let mut opening = routes
            .iter()
            .filter(|line| wiki::text(line, "page") == Some(page))
            .peekable();
        if page == ERROR {
            asked.visits.push(nowhere(page));
        } else if let Some((_, layout)) = ERRORS.iter().find(|(name, _)| *name == page) {
            // An error of a layout no row's page stands in is never drawn.
            let missing = rowed
                .iter()
                .filter(|one| one.layout.as_deref() == Some(*layout));
            for one in missing {
                let route = routes
                    .iter()
                    .find(|line| wiki::text(line, "page") == Some(one.page.as_str()));
                let Some(route) = route else { continue };
                let path = wiki::text(route, "uri").unwrap_or_default();
                asked.visits.push(Visit {
                    page: page.to_owned(),
                    path: missed(path),
                    signed_in: signed(route),
                    role: most(route, &routes),
                    row: None,
                    key: None,
                    status: 404,
                    mailed: false,
                });
                break;
            }
        } else if opening.peek().is_none() {
            faults.push(format!(
                "{page}: no route of `surface.jsonl` opens it, so it is not audited; give it \
                 one, or remove its spec"
            ));
        }
        for route in opening {
            let path = wiki::text(route, "uri").unwrap_or_default();
            let mut row = None;
            let about = rowed.iter().find(|one| one.page == page);
            let key = about.and_then(|one| one.parameter.field.clone());
            // An invitation's page is opened by its link, which a member's row mails.
            let mailed = page == members::INVITED;
            if let Some(table) = member(&members, mailed, path, &routes, &mut asked.rows) {
                row = Some(table);
            } else if path.contains('{') {
                let table = table_at(
                    about.or_else(|| beneath(&rowed, &routes, path)),
                    path,
                    &specs,
                );
                let table = table.as_str();
                let made = need(table, &specs, &routes, &mut Vec::new(), &mut asked.rows);
                if let Err(reason) = made {
                    faults.push(format!(
                        "{page}: `{path}` has a parameter and no example, so it is not audited: \
                         {reason}"
                    ));
                    continue;
                }
                row = Some(table.to_owned());
                keyed(&mut asked.rows, table, key.as_deref(), &specs);
            }
            asked.visits.push(Visit {
                page: page.to_owned(),
                path: path.to_owned(),
                signed_in: signed(route),
                role: most(route, &routes),
                row,
                key,
                status: 200,
                mailed,
            });
        }
    }
    Ok((asked, faults))
}

/// The visit of the app's error page, at an address no route has, signed out.
fn nowhere(page: &str) -> Visit {
    Visit {
        page: page.to_owned(),
        path: NOWHERE.to_owned(),
        signed_in: false,
        role: None,
        row: None,
        key: None,
        status: 404,
        mailed: false,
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

/// The row's page by id whose address `path` stands under, as an action's form for anyone
/// stands under it: `/notices/{id}/ask-about-notice` under `/notices/{id}`.
fn beneath<'rows>(
    rowed: &'rows [page::Rowed],
    routes: &[&Json],
    path: &str,
) -> Option<&'rows page::Rowed> {
    rowed.iter().find(|one| {
        let uri = routes
            .iter()
            .find(|line| wiki::text(line, "page") == Some(one.page.as_str()))
            .and_then(|line| wiki::text(line, "uri"));
        one.parameter.field.is_none()
            && uri.is_some_and(|uri| {
                path.strip_prefix(uri)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
    })
}

/// The table of the members page whose member stands in for the parameter of
/// `path`, or for the link that is `mailed`, with that member among `rows`; none
/// when no members page has it.
fn member(
    members: &[(String, String)],
    mailed: bool,
    path: &str,
    routes: &[&Json],
    rows: &mut Vec<Row>,
) -> Option<String> {
    let (table, spec) = members
        .iter()
        .find(|(table, _)| mailed || path.starts_with(&format!("/{table}/")))?;
    if !rows.iter().any(|row| row.table == *table) {
        rows.push(made_member(table, spec, routes));
    }
    Some(table.clone())
}

/// A member of the members page at `/{table}`, whose spec is at `spec`, made by
/// its form as one who may open it: a name, an email, and the first role.
fn made_member(table: &str, spec: &str, routes: &[&Json]) -> Row {
    let opens = routes
        .iter()
        .find(|line| wiki::text(line, "page") == Some(table));
    let typed = |name: &str, text: &str| Value {
        name: name.to_owned(),
        kind: Control::Text,
        text: text.to_owned(),
    };
    Row {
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
        role: opens.and_then(|line| most(line, routes)),
        keys: Vec::new(),
    }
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

/// The row of `table` among `rows` made so that a page about one shows it: its
/// `key` read from its page, and the value its entity's `[public]` keeps to.
fn keyed(rows: &mut [Row], table: &str, key: Option<&str>, specs: &[(String, Spec)]) {
    let Some(row) = rows.iter_mut().find(|row| row.table == table) else {
        return;
    };
    if let Some(key) = key.filter(|key| !row.keys.iter().any(|one| one == key)) {
        row.keys.push(key.to_owned());
    }
    let public = specs
        .iter()
        .find(|(_, spec)| spec.table == table)
        .and_then(|(_, spec)| spec.public.as_ref());
    let kept = public.and_then(|one| Some((one.when.as_deref()?, one.is.first()?)));
    if let Some((field, value)) = kept {
        for given in row.values.iter_mut().filter(|given| given.name == field) {
            given.text.clone_from(value);
        }
    }
}

/// Whether an entry of the list `key` of `line` is what `wanted` says.
fn holds(line: &Json, key: &str, wanted: impl Fn(&str) -> bool) -> bool {
    line.get(key)
        .and_then(Json::as_array)
        .is_some_and(|all| all.iter().filter_map(Json::as_str).any(wanted))
}

/// The role to open `route` as, of those it is for: the one the most of the
/// app's `routes` are for, so that a page is seen with all it offers. None
/// when any user may open it.
fn most(route: &Json, routes: &[&Json]) -> Option<String> {
    let of = |line: &Json, role: &str| holds(line, "roles", |one| one == role);
    let roles = route.get("roles").and_then(Json::as_array)?;
    roles
        .iter()
        .filter_map(Json::as_str)
        .rev()
        .max_by_key(|role| routes.iter().filter(|line| of(line, role)).count())
        .map(str::to_owned)
}

/// Puts a row of `table` in `rows`, after each row it refers to. `within` is
/// the tables whose rows wait for this one.
///
/// # Errors
///
/// Why none can be made, with what to write so that one can.
fn need(
    table: &str,
    specs: &[(String, Spec)],
    routes: &[&Json],
    within: &mut Vec<String>,
    rows: &mut Vec<Row>,
) -> Result<(), String> {
    if rows.iter().any(|row| row.table == table) {
        return Ok(());
    }
    if within.iter().any(|one| one == table) {
        return Err(format!(
            "a row of `{table}` needs another of `{table}` before it, by way of what it refers \
             to; make one of those references `optional`"
        ));
    }
    let Some((path, spec)) = specs.iter().find(|(_, spec)| spec.table == table) else {
        return Err(format!("no entity of the app has the table `{table}`"));
    };
    let create = format!("{table}/create");
    let opens = routes
        .iter()
        .find(|line| wiki::text(line, "page") == Some(&create));
    let form = opens.and_then(|line| wiki::text(line, "uri"));
    // With no form, the row's id is read from its list, by one who may open it.
    let index = format!("{table}/index");
    let lists = routes
        .iter()
        .find(|line| wiki::text(line, "page") == Some(&index));
    let mut row = Row {
        table: table.to_owned(),
        spec: path.clone(),
        form: form.map(str::to_owned),
        command: Vec::new(),
        values: Vec::new(),
        needs: Vec::new(),
        role: opens.or(lists).and_then(|line| most(line, routes)),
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
        return Ok(());
    }
    within.push(table.to_owned());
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
            let target = specs.iter().find(|(_, spec)| spec.name == to);
            match target {
                Some((_, target)) => {
                    need(&target.table, specs, routes, within, rows)?;
                    row.needs.push(target.table.clone());
                    // A control that searches is given the row made, by its id.
                    if field.searches()
                        && let Some(value) = value.as_mut()
                    {
                        value.text.clone_from(&target.table);
                    }
                }
                // A member of the staff: who signs in to make the row is one.
                None if to == "User" => {}
                None => return Err(format!("`{to}` is no entity of the app")),
            }
        }
        row.values.extend(value);
    }
    within.pop();
    rows.push(row);
    Ok(())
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
