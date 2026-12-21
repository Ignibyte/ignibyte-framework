//! What the shell writes from the app's pages: the links of the nav, and which
//! layout each page stands in.

use serde::Serialize;

use crate::catalog;
use crate::compose::APP;
use crate::compose::Library;
use crate::engine::Planned;
use crate::error::Error;
use crate::outputs;
use crate::role::Access;

/// The shell's outputs that are these files.
pub(crate) const OUTPUTS: [&str; 2] = ["page-nav", "page-layouts"];

/// The layouts of the shell's that an error is drawn in, as a page in one.
const ERRED: [&str; 2] = ["Public", "Print"];

/// The regions that say which page is open, sent with `main`.
const FOLLOW: [&str; 2] = ["nav", "aside"];

/// A link of the nav.
#[derive(Clone, Debug)]
pub(crate) struct Link {
    /// What it says.
    pub(crate) label: String,
    /// Where it leads.
    pub(crate) href: String,
    /// Its icon.
    pub(crate) icon: Option<String>,
    /// The heading it stands under.
    pub(crate) group: Option<String>,
    /// Who may open what it leads to.
    pub(crate) access: Access,
}

/// A page whose layout is not the app's.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Framed {
    /// The page's template, as `pages.feedback`.
    pub(crate) view: String,
    /// The layout, in Pascal case.
    pub(crate) layout: String,
    /// Its route, when it is a page of the app's own.
    pub(crate) path: Option<String>,
    /// Where its layout leads home, when its `[frame]` says.
    pub(crate) home: Option<String>,
}

/// A page's route in a layout an error is drawn in, as the template has it.
#[derive(Debug, Serialize)]
struct Placed {
    /// The route: `/cars/{slug}`.
    path: String,
    /// The layout's template: `public`.
    layout: String,
    /// Where an error under it leads home: its page's home, or `/`.
    home: String,
}

/// A link, as the template has it.
#[derive(Debug, Serialize)]
struct Shown<'link> {
    label: &'link str,
    href: &'link str,
    icon: &'link str,
    group: &'link str,
    /// Who sees it, as the variant of the generated `Who`.
    who: String,
}

/// What the template of the nav is given.
#[derive(Debug, Serialize)]
struct Nav<'links> {
    links: Vec<Shown<'links>>,
    /// Whether one is for a signed-in user alone.
    signed: bool,
    /// Whether one is for some roles.
    named: bool,
}

/// A layout, as the template has it.
#[derive(Debug, Serialize)]
struct Layout {
    /// Its constant: `SALES_TEAM`.
    constant: String,
    /// Its template under `layouts/`: `sales-team`.
    name: String,
    /// What it is for.
    about: String,
    /// Its regions, as the items of a Rust slice, `main` first.
    regions: String,
    /// Those that follow `main`, as the same.
    follow: String,
    /// The pages that stand in it, as a Rust pattern.
    views: String,
}

/// What the template of the layouts is given.
#[derive(Debug, Serialize)]
struct Layouts {
    /// The app's own, which a page that names none has.
    app: Layout,
    /// The others a page names.
    others: Vec<Layout>,
    /// The pages in a layout an error is drawn in.
    placed: Vec<Placed>,
    /// The path of the page a guest who opens `/` is sent to, when one is.
    guests: Option<String>,
}

/// The two files, for an app with `links` beside its home page's, whose pages
/// with a layout of the app's own are `framed`, and whose guests are sent from
/// `/` to the page at `guests`, when one is.
///
/// # Errors
///
/// [`Error::Refused`] when the app has not its own layout, and what
/// [`outputs::rendered`] returns.
pub(crate) fn plan(
    links: &[Link],
    framed: &[Framed],
    library: &Library,
    guests: Option<&str>,
) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("shell")?;
    let nav = Nav {
        links: links.iter().map(shown).collect(),
        signed: links.iter().any(|link| link.access == Access::User),
        named: links.iter().any(|link| !link.access.roles().is_empty()),
    };
    let mut names: Vec<&str> = framed.iter().map(|one| one.layout.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let app = layout(APP, &[], library).ok_or_else(|| {
        Error::Refused("the app has not its layout; `ignibyte regenerate` writes it".to_owned())
    })?;
    let mut layouts = Vec::new();
    for name in names {
        layouts.extend(layout(name, framed, library));
    }
    let placed = framed
        .iter()
        .filter(|one| ERRED.contains(&one.layout.as_str()))
        .filter_map(|one| {
            Some(Placed {
                path: one.path.clone()?,
                layout: one.layout.to_lowercase(),
                home: one.home.clone().unwrap_or_else(|| "/".to_owned()),
            })
        })
        .collect();
    let [nav_id, layouts_id] = OUTPUTS;
    Ok(vec![
        outputs::rendered(&recipe, recipe.output(nav_id)?, &[], &nav)?,
        outputs::rendered(
            &recipe,
            recipe.output(layouts_id)?,
            &[],
            &Layouts {
                app,
                others: layouts,
                placed,
                guests: guests.map(str::to_owned),
            },
        )?,
    ])
}

/// The layout `name` as the template has it, with those of `framed` that stand
/// in it; none when the app has not such a layout.
fn layout(name: &str, framed: &[Framed], library: &Library) -> Option<Layout> {
    let part = library.layouts.get(name)?;
    let stem = part.template.rsplit('.').next().unwrap_or_default();
    let follow: Vec<String> = part
        .marked
        .iter()
        .filter(|region| FOLLOW.contains(&region.as_str()))
        .cloned()
        .collect();
    let views: Vec<String> = framed
        .iter()
        .filter(|one| one.layout == name)
        .map(|one| format!("\"{}\"", one.view))
        .collect();
    Some(Layout {
        constant: stem.replace('-', "_").to_uppercase(),
        name: stem.to_owned(),
        about: part.declared.about.clone(),
        regions: slice(&part.marked),
        follow: slice(&follow),
        views: views.join(" | "),
    })
}

/// `names` as the items of a Rust slice of strings.
fn slice(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    names.join(", ")
}

/// `link` as the template has it.
fn shown(link: &Link) -> Shown<'_> {
    Shown {
        label: &link.label,
        href: &link.href,
        icon: link.icon.as_deref().unwrap_or_default(),
        group: link.group.as_deref().unwrap_or_default(),
        who: match &link.access {
            Access::Anyone => "Who::Anyone".to_owned(),
            Access::User => "Who::User".to_owned(),
            Access::Roles(_) => format!("Who::Of({})", link.access.rust().unwrap_or_default()),
        },
    }
}
