//! The `role` recipe: `ignibyte make:role` writes a role of the app's, and
//! [`Access`] is who a spec says may do a thing.
//!
//! A role is a file in `roles/`, and `src/roles/` is generated from them all.
//! An entity's `[access]` and a page's `access` name roles; the routes they
//! write are held to those by the generated middleware `only`.

use std::fmt;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::catalog::Recipe;
use crate::crud;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;
use crate::product;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::shell;
use crate::surface::Item;

/// The folder of the specs.
const FOLDER: &str = "roles";

/// What a spec's file name ends in.
const SUFFIX: &str = ".role.toml";

/// The output whose file says the app has roles.
const MARK: &str = "roles";

/// The longest name the column `users.role` holds.
const LONGEST: usize = 40;

/// What a spec and the command line call any signed-in user.
const USER: &str = "user";

/// What they call anyone at all.
const ANYONE: &str = "anyone";

/// What a role may not be called: what an `access` or an actor says besides.
const RESERVED: [&str; 3] = [USER, ANYONE, "system"];

/// Who may do a thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    /// A signed-in user, of any role or none.
    User,
    /// Anyone, signed in or not.
    Anyone,
    /// A user of one of these roles.
    Roles(Vec<String>),
}

/// A role of the app's.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Role {
    /// Its name, in kebab case.
    name: String,
    /// One line saying what it is for.
    about: String,
}

/// What the template is given of one role.
#[derive(Debug, Serialize)]
struct View<'role> {
    /// The enum's variant: `SalesManager`.
    variant: String,
    /// The name: `sales-manager`.
    name: &'role str,
    /// The name a person reads: `Sales manager`.
    label: String,
    /// What it is for.
    about: &'role str,
}

/// What the template is given.
#[derive(Debug, Serialize)]
struct Listing<'role> {
    /// Each role, by its file.
    roles: Vec<View<'role>>,
    /// The line of TypeScript that names them.
    typescript: String,
}

impl Access {
    /// What `text` of the command line says: `user`, `anyone`, or roles with
    /// a `,` between them.
    pub(crate) fn parse(text: &str) -> Self {
        match text {
            USER => Self::User,
            ANYONE => Self::Anyone,
            roles => Self::Roles(roles.split(',').map(str::to_owned).collect()),
        }
    }

    /// The roles it names; none for any user and for anyone.
    pub(crate) fn roles(&self) -> &[String] {
        match self {
            Self::Roles(roles) => roles,
            Self::User | Self::Anyone => &[],
        }
    }

    /// Whether everyone it lets in is let in by `other` too.
    pub(crate) fn is_within(&self, other: &Self) -> bool {
        match (self, other) {
            (_, Self::Anyone) | (Self::User | Self::Roles(_), Self::User) => true,
            (Self::Roles(own), Self::Roles(wider)) => own.iter().all(|one| wider.contains(one)),
            (Self::Anyone, _) | (Self::User, Self::Roles(_)) => false,
        }
    }

    /// What is wrong with it as `key`, one line each, in an app whose roles
    /// are `known`.
    pub(crate) fn problems(&self, key: &str, known: &[String]) -> Vec<String> {
        let Self::Roles(roles) = self else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if roles.is_empty() {
            out.push(format!(
                "`{key}` names no role, so no one could; name one, or say `\"{USER}\"` for any \
                 signed-in user"
            ));
        }
        for (nth, role) in roles.iter().enumerate() {
            if roles.iter().take(nth).any(|earlier| earlier == role) {
                out.push(format!("`{key}` names `{role}` twice"));
            } else if !known.contains(role) {
                out.push(format!(
                    "`{key}` names `{role}`, which is no role of the app; {}",
                    way(role, known)
                ));
            }
        }
        out
    }

    /// The roles as the Rust of a slice of them; none for any user and for
    /// anyone.
    pub(crate) fn rust(&self) -> Option<String> {
        match self {
            Self::Roles(roles) => Some(format!(
                "&[{}]",
                roles
                    .iter()
                    .map(|role| format!("Role::{}", variant(role)))
                    .collect::<Vec<String>>()
                    .join(", ")
            )),
            Self::User | Self::Anyone => None,
        }
    }

    /// The roles as the JSON of a link of the nav; none when every signed-in
    /// user may follow it.
    pub(crate) fn json(&self) -> Option<String> {
        match self {
            Self::Roles(roles) => Some(entity::list(roles)),
            Self::User | Self::Anyone => None,
        }
    }
}

/// It as a spec has it.
impl fmt::Display for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User => f.write_str(&entity::quote(USER)),
            Self::Anyone => f.write_str(&entity::quote(ANYONE)),
            Self::Roles(roles) => f.write_str(&entity::list(roles)),
        }
    }
}

impl<'de> Deserialize<'de> for Access {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;

        /// The two shapes it has in a spec.
        #[derive(Deserialize)]
        #[serde(
            untagged,
            expecting = "who may is `\"user\"`, `\"anyone\"` or a list of roles, as `[\"admin\"]`"
        )]
        enum Shape {
            /// A word.
            Word(String),
            /// Roles.
            Roles(Vec<String>),
        }
        match Shape::deserialize(deserializer)? {
            Shape::Word(word) if word == USER => Ok(Self::User),
            Shape::Word(word) if word == ANYONE => Ok(Self::Anyone),
            Shape::Word(word) => Err(D::Error::custom(format!(
                "who may is `\"{USER}\"`, `\"{ANYONE}\"` or a list of roles, as `[\"{word}\"]`"
            ))),
            Shape::Roles(roles) => Ok(Self::Roles(roles)),
        }
    }
}

impl Record for Role {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let name = &self.name;
        if !product::is_kebab(name, 1) || name.len() > LONGEST {
            out.push(format!(
                "`{name}` is no role's name: lower-case words joined by `-`, as `sales-manager`, \
                 of at most {LONGEST} characters"
            ));
        } else if RESERVED.contains(&name.as_str()) {
            out.push(format!(
                "`{name}` is what a spec calls someone of any role or none; give the role \
                 another name"
            ));
        }
        if self.about.trim().is_empty() || self.about.chars().any(char::is_control) {
            out.push("`about` says what the role is for, on one line".to_owned());
        }
        out
    }
}

/// How to get the role `role` in an app whose roles are `known`.
fn way(role: &str, known: &[String]) -> String {
    let make = format!("`ignibyte make:role {role} --about …` makes it");
    if known.is_empty() {
        make
    } else {
        let names: Vec<String> = known.iter().map(|one| format!("`{one}`")).collect();
        format!("it has {}, and {make}", names.join(", "))
    }
}

/// The variant of the generated `Role` that is the role `name`.
fn variant(name: &str) -> String {
    rules::pascal(&name.replace('-', "_"))
}

/// Every role of the app at `root`, with its spec's path.
fn all(root: &Path) -> Result<Vec<(String, Role)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// The names of the app's roles.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn names(root: &Path) -> Result<Vec<String>, Error> {
    Ok(all(root)?.into_iter().map(|(_, role)| role.name).collect())
}

/// Every role of the app as the surface names it.
///
/// # Errors
///
/// What [`names`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, role)| {
            let item = Item {
                path,
                name: role.name,
                about: Some(role.about),
                ..Item::default()
            };
            ("role", item)
        })
        .collect())
}

/// Whether the app at `root` has roles.
///
/// # Errors
///
/// [`Error::Io`] when the generated module cannot be read.
pub(crate) fn present(root: &Path) -> Result<bool, Error> {
    let recipe = catalog::recipe("role")?;
    Ok(engine::read(&root.join(&recipe.output(MARK)?.path))?.is_some())
}

/// `ignibyte make:role`: the role `name`, which is for what `about` says. The
/// first one writes the column's migration, whose version `at` may give.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell or has the role,
/// [`Error::Specs`] when it is refused, and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    name: &str,
    about: &str,
    at: Option<&str>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, whose users a role is for; run `ignibyte make:shell` first"
                .to_owned(),
        ));
    }
    let role = Role {
        name: name.to_owned(),
        about: about.to_owned(),
    };
    let problems = role.problems();
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let recipe = catalog::recipe("role")?;
    let seam = Planned {
        path: render::path(&recipe, &recipe.output("spec")?.path, &[("file", name)])?,
        kind: recipe.output("spec")?.kind,
        recipe: recipe.id.clone(),
        text: format!(
            "name = {}\nabout = {}\n",
            entity::quote(name),
            entity::quote(about)
        ),
        region: None,
        anchor: None,
    };
    record::absent(
        root,
        &format!("make:role {name}"),
        std::slice::from_ref(&seam),
    )?;
    let mut roles = all(root)?;
    roles.push((seam.path.clone(), role));
    roles.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut out = vec![seam];
    if !present(root)? {
        let version = entity::version(root, at)?;
        let output = recipe.output("migration")?;
        let mut migration = shell::planned(&recipe, output)?;
        migration.path = render::path(&recipe, &output.path, &[("version", &version)])?;
        out.push(migration);
    }
    out.extend(plan(&recipe, &roles)?);
    out.extend(shell::with_roles(root)?);
    engine::apply(root, &out, mode)
}

/// What `regenerate` writes for the roles; nothing in an app that never had
/// one.
///
/// # Errors
///
/// [`Error::Specs`] for a spec that is refused, and when the last role is
/// gone from an app that had one.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let roles = all(root)?;
    if roles.is_empty() {
        if present(root)? {
            return Err(Error::Specs(vec![format!(
                "{FOLDER}/: the app has `src/roles/` and no role is left; `ignibyte make:role` \
                 makes one"
            )]));
        }
        return Ok(Vec::new());
    }
    let recipe = catalog::recipe("role")?;
    let seam = recipe.output("spec")?;
    let mut out: Vec<Planned> = roles
        .iter()
        .map(|(path, _)| Planned {
            path: path.clone(),
            kind: seam.kind,
            recipe: recipe.id.clone(),
            text: String::new(),
            region: None,
            anchor: None,
        })
        .collect();
    out.extend(plan(&recipe, &roles)?);
    Ok(out)
}

/// What is generated from `roles`, and the lines that call it.
fn plan(recipe: &Recipe, roles: &[(String, Role)]) -> Result<Vec<Planned>, Error> {
    let quoted = roles.iter().map(|(_, role)| format!("'{}'", role.name));
    let listing = Listing {
        typescript: rules::constant("roles", quoted),
        roles: roles
            .iter()
            .map(|(_, role)| View {
                variant: variant(&role.name),
                name: &role.name,
                label: rules::sentence(&role.name.replace('-', "_")),
                about: &role.about,
            })
            .collect(),
    };
    let mut out = Vec::new();
    for id in [MARK, "type"] {
        out.push(crud::rendered(recipe, recipe.output(id)?, &[], &listing)?);
    }
    for id in ["core", "user-wire", "module-wire"] {
        out.push(shell::planned(recipe, recipe.output(id)?)?);
    }
    Ok(out)
}
