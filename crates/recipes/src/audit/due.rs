//! What each of an app's identities is due at each page a route opens: the page,
//! a refusal, or another page it is sent to. Who may is read from the app's
//! committed surface, and where a redirect leads from the marks of its own source.

use std::fmt;
use std::fmt::Display;
use std::fmt::Formatter;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value as Json;

use crate::engine;
use crate::error::Error;
use crate::page;
use crate::surface;
use crate::wiki;

/// The app's own page of an error, in the app's layout.
const ERROR: &str = "error";

/// The mark of the page a guest signs in at, where `Authenticate` sends them.
const LOGIN: &str = "login";

/// The mark of a signed-in user's home, where `RedirectIfAuthenticated` sends them.
const HOME: &str = "home";

/// Where Laravel sends a signed-in user when no page has the mark [`HOME`], and the
/// address a guest may be sent on from.
const ROOT: &str = "/";

/// What a role's name follows, as an identity is written down.
const ROLE: &str = "role:";

/// Who opens a page.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(from = "String", into = "String")]
pub enum Who {
    /// Someone who is not signed in.
    Guest,
    /// A user of an app that has no role.
    User,
    /// A user with no role, of an app that has some.
    Plain,
    /// A user of the role named.
    Role(String),
}

impl Who {
    /// Each identity of the app whose surface is `lines`: a guest, a user with no
    /// role, and one of each role.
    fn all(lines: &[Json]) -> Vec<Self> {
        let roles: Vec<Self> = lines
            .iter()
            .filter(|line| wiki::text(line, "kind") == Some("role"))
            .map(|line| Self::Role(wiki::name(line).to_owned()))
            .collect();
        let plain = if roles.is_empty() {
            Self::User
        } else {
            Self::Plain
        };
        [Self::Guest, plain].into_iter().chain(roles).collect()
    }

    /// The role it has.
    fn role(&self) -> Option<&str> {
        match self {
            Self::Role(name) => Some(name),
            Self::Guest | Self::User | Self::Plain => None,
        }
    }
}

impl From<Who> for String {
    fn from(who: Who) -> Self {
        match who {
            Who::Guest => "guest".to_owned(),
            Who::User => "user".to_owned(),
            Who::Plain => "no-role".to_owned(),
            Who::Role(name) => format!("{ROLE}{name}"),
        }
    }
}

impl From<String> for Who {
    fn from(text: String) -> Self {
        match text.as_str() {
            "guest" => Self::Guest,
            "user" => Self::User,
            "no-role" => Self::Plain,
            other => Self::Role(other.strip_prefix(ROLE).unwrap_or(other).to_owned()),
        }
    }
}

impl Display for Who {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Guest => "a guest",
            Self::User => "a user",
            Self::Plain => "a user with no role",
            Self::Role(name) => name,
        })
    }
}

/// What an identity is due where it opens a page.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Due {
    /// The page itself.
    Opened {
        /// The status it is answered with: 200, but for the page of an error.
        status: u16,
    },
    /// A 403, with the page of an error.
    Refused {
        /// That page, which stands in the layout of the address.
        page: String,
    },
    /// One redirect, and the page it leads to.
    Sent {
        /// Its `Location`.
        to: String,
        /// The page there.
        page: String,
    },
}

impl Display for Due {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opened { status } => write!(f, "{status}"),
            Self::Refused { page } => write!(f, "403 with the page `{page}`"),
            Self::Sent { to, page } => {
                write!(f, "sent to `{to}`, and 200 there with the page `{page}`")
            }
        }
    }
}

/// What one identity is due at one page.
#[derive(Clone, Debug)]
pub struct Expected {
    /// The page.
    pub page: String,
    /// The path of the route that opens it, with its parameter.
    pub path: String,
    /// Who opens it.
    pub who: Who,
    /// What they are due.
    pub due: Due,
    /// In whose round: their own when the page opens for them, else that of an identity
    /// it is for, who opens it at the same address first.
    pub round: Who,
}

impl Display for Expected {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            page,
            path,
            who,
            due,
            round,
        } = self;
        write!(f, "{page} `{path}` as {who}: {due}")?;
        if who == round {
            Ok(())
        } else {
            write!(f, ", in the round of {round}")
        }
    }
}

/// A page a redirect leads to.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    /// Its address.
    pub(crate) path: String,
    /// Its name.
    pub(crate) page: String,
}

/// Where the app sends whom a page is not for.
#[derive(Clone, Debug, Default)]
pub(crate) struct Places {
    /// A guest, from a page for signed-in users.
    login: Option<Place>,
    /// A signed-in user, from a page for guests alone.
    pub(crate) home: Option<Place>,
    /// A guest who opens `/`, when a page of the app is the guests' home.
    guests: Option<Place>,
}

impl Places {
    /// Those of the app at `root`, whose surface is `lines`.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when a handler cannot be read, and what [`page::guests`]
    /// returns.
    pub(crate) fn read(root: &Path, lines: &[Json]) -> Result<Self, Error> {
        Ok(Self {
            login: place(root, lines, LOGIN)?,
            home: place(root, lines, HOME)?.or_else(|| {
                let page = opened(lines).find(|one| one.path == ROOT)?;
                Some(page.place())
            }),
            guests: page::guests(root)?.map(|(path, page)| Place { path, page }),
        })
    }
}

/// The page of the surface `lines` whose handler the source of the app at `root` marks
/// `#[laravel::auth::page(<mark>)]`.
fn place(root: &Path, lines: &[Json], mark: &str) -> Result<Option<Place>, Error> {
    for line in opened(lines) {
        let (Some(file), Some(handler)) = (line.file, line.handler.rsplit("::").next()) else {
            continue;
        };
        let text = engine::read(&root.join(file))?.unwrap_or_default();
        if marked(&text, mark) == Some(handler) {
            return Ok(Some(line.place()));
        }
    }
    Ok(None)
}

/// The function of the Rust `text` that has the mark `page(<mark>)`.
fn marked<'text>(text: &'text str, mark: &str) -> Option<&'text str> {
    let ends = format!("page({mark})]");
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .skip_while(|line| !(line.starts_with("#[") && line.ends_with(&ends)));
    let (_, named) = lines.find_map(|line| line.split_once("fn "))?;
    named.split(['(', '<']).next()
}

/// A route of the surface that opens a page.
#[derive(Clone, Copy, Debug)]
struct Route<'line> {
    /// The page.
    page: &'line str,
    /// Its path.
    path: &'line str,
    /// Its handler's path in Rust.
    handler: &'line str,
    /// The handler's file.
    file: Option<&'line str>,
    /// The line itself.
    line: &'line Json,
}

impl Route<'_> {
    /// Where it is, as a redirect names it.
    fn place(&self) -> Place {
        Place {
            path: self.path.to_owned(),
            page: self.page.to_owned(),
        }
    }

    /// Whether it runs through the middleware `name` of Laravel's.
    fn runs_through(&self, name: &str) -> bool {
        holds(self.line, "middleware", |one| {
            one.rsplit("::").next() == Some(name)
        })
    }

    /// Whether it is for no one but the roles it names, and `role` is none of them.
    fn is_closed_to(&self, role: Option<&str>) -> bool {
        let names = holds(self.line, "roles", |_| true);
        names && !holds(self.line, "roles", |one| Some(one) == role)
    }
}

/// Each route of `lines` that opens a page: one of a field's files gives back a file,
/// and one of a reference's choices a list of them.
fn opened(lines: &[Json]) -> impl Iterator<Item = Route<'_>> {
    lines.iter().filter_map(|line| {
        let is_opening = wiki::text(line, "kind") == Some("route")
            && holds(line, "methods", |method| method == "GET")
            && wiki::text(line, "files").is_none()
            && wiki::text(line, "choices").is_none();
        Some(Route {
            page: wiki::text(line, "page").filter(|_| is_opening)?,
            path: wiki::text(line, "uri")?,
            handler: wiki::text(line, "handler").unwrap_or_default(),
            file: wiki::text(line, "path"),
            line,
        })
    })
}

/// Whether an entry of the list `key` of `line` is what `wanted` says.
pub(crate) fn holds(line: &Json, key: &str, wanted: impl Fn(&str) -> bool) -> bool {
    line.get(key)
        .and_then(Json::as_array)
        .is_some_and(|all| all.iter().filter_map(Json::as_str).any(wanted))
}

/// The surface of an app, and what its pages are held to.
#[derive(Debug)]
pub(crate) struct App {
    /// Each line of its surface.
    pub(crate) lines: Vec<Json>,
    /// Its identities.
    pub(crate) identities: Vec<Who>,
    /// Where it sends whom.
    pub(crate) places: Places,
}

impl App {
    /// The app at `root`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when it has no surface, and what [`Places::read`] returns.
    pub(crate) fn read(root: &Path) -> Result<Self, Error> {
        let lines = surface::committed(root)?;
        Ok(Self {
            identities: Who::all(&lines),
            places: Places::read(root, &lines)?,
            lines,
        })
    }

    /// Its user with no role.
    pub(crate) fn plain(&self) -> Who {
        let mut named = self.identities.iter();
        named
            .find(|who| matches!(who, Who::User | Who::Plain))
            .cloned()
            .unwrap_or(Who::User)
    }

    /// Who opens the route `line` of those it is for: a user of the role the most of the
    /// app's routes are for, so that a page is seen with all it offers; its user with no
    /// role when any user may.
    pub(crate) fn opener(&self, line: &Json) -> Who {
        let of = |role: &str| {
            let routes = self.lines.iter().filter(|line| {
                wiki::text(line, "kind") == Some("route")
                    && holds(line, "methods", |method| method == "GET")
            });
            routes
                .filter(|line| holds(line, "roles", |one| one == role))
                .count()
        };
        let roles = line.get("roles").and_then(Json::as_array);
        let named = roles.into_iter().flatten().filter_map(Json::as_str).rev();
        named
            .max_by_key(|role| of(role))
            .map_or_else(|| self.plain(), |role| Who::Role(role.to_owned()))
    }

    /// The path of each route that opens a page, with that page.
    pub(crate) fn opened(&self) -> Vec<(String, String)> {
        opened(&self.lines)
            .map(|route| (route.page.to_owned(), route.path.to_owned()))
            .collect()
    }

    /// What each identity is due at each page a route opens.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when someone is to be sent on, and the app marks no page to
    /// send them to.
    pub(crate) fn expected(&self) -> Result<Vec<Expected>, Error> {
        let mut out = Vec::new();
        for route in opened(&self.lines) {
            for who in &self.identities {
                let due = self.due(&route, who)?;
                let round = if matches!(due, Due::Opened { .. }) {
                    who.clone()
                } else if route.runs_through("RedirectIfAuthenticated") {
                    Who::Guest
                } else {
                    self.opener(route.line)
                };
                out.push(Expected {
                    page: route.page.to_owned(),
                    path: route.path.to_owned(),
                    who: who.clone(),
                    due,
                    round,
                });
            }
        }
        Ok(out)
    }

    /// What `who` is due at `route`.
    fn due(&self, route: &Route<'_>, who: &Who) -> Result<Due, Error> {
        let is_guest = *who == Who::Guest;
        let is_signed = route.runs_through("Authenticate");
        if route.runs_through("RedirectIfAuthenticated") && !is_guest {
            sent(self.places.home.as_ref(), HOME, route)
        } else if is_signed && is_guest {
            sent(self.places.login.as_ref(), LOGIN, route)
        } else if is_signed && route.is_closed_to(who.role()) {
            Ok(Due::Refused {
                page: self.error_at(route),
            })
        } else if is_guest
            && route.path == ROOT
            && let Some(guests) = &self.places.guests
        {
            sent(Some(guests), HOME, route)
        } else {
            Ok(Due::Opened { status: 200 })
        }
    }

    /// The page an error at `route` is answered with, by the rule the shell's
    /// `layouts::at` has: that of the layout `Public` or `Print` when the route is one of
    /// such a page, or else is under one, the longest there is.
    fn error_at(&self, route: &Route<'_>) -> String {
        let placed: Vec<(&str, &str)> = opened(&self.lines)
            // An action's page is under the page of its row, whose layout says it.
            .filter(|one| !one.page.starts_with("actions/"))
            .filter_map(|one| Some((one.path, self.error_of(one.page)?)))
            .collect();
        let exact = placed
            .iter()
            .find(|(pattern, _)| under(pattern, route.path) == Some(true));
        exact
            .or_else(|| {
                placed
                    .iter()
                    .filter(|(pattern, _)| under(pattern, route.path).is_some())
                    .max_by_key(|(pattern, _)| pattern.split('/').count())
            })
            .map_or(ERROR, |(_, error)| error)
            .to_owned()
    }

    /// The page of an error in the layout of `page`, when that is `Public` or `Print`.
    fn error_of(&self, page: &str) -> Option<&'static str> {
        let line = self.lines.iter().find(|line| {
            wiki::text(line, "kind") == Some("page") && wiki::text(line, "name") == Some(page)
        })?;
        match wiki::text(line, "layout")? {
            "Public" => Some("error-public"),
            "Print" => Some("error-print"),
            _ => None,
        }
    }
}

/// What someone is due who is sent on from `route` to `place`, the page marked `mark`.
fn sent(place: Option<&Place>, mark: &str, route: &Route<'_>) -> Result<Due, Error> {
    let Some(Place { path, page }) = place.cloned() else {
        return Err(Error::Refused(format!(
            "`{}` sends on whom it is not for, and no page's handler has the mark \
             `#[laravel::auth::page({mark})]`",
            route.path
        )));
    };
    Ok(Due::Sent { to: path, page })
}

/// Whether `path` is under the route `pattern`, a parameter of it standing for any
/// segment: whether it is that route itself, or none when it is not under it.
fn under(pattern: &str, path: &str) -> Option<bool> {
    let mut given = path.split('/');
    let fits = pattern.split('/').all(|part| {
        given
            .next()
            .is_some_and(|one| part == one || part.starts_with('{') && !one.is_empty())
    });
    fits.then(|| given.next().is_none())
}

/// What each identity of the app at `root` is due at each page a route opens.
///
/// # Errors
///
/// When the surface, a mark or a page's spec cannot be read, or the app has no page a
/// guest or a signed-in user is to be sent to.
pub fn expected(root: &Path) -> Result<Vec<Expected>, Error> {
    App::read(root)?.expected()
}
