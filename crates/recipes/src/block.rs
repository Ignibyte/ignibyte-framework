//! The `block` recipe: something shown on many pages, such as who is online.
//! Its spec, in `blocks/`, says which pages, which region and who sees it. The
//! recipe puts the component into each page that matches as the page is
//! composed, and writes what reads each block for a page that is drawn. The
//! function that says where a block stands is the app's own file, so the pages
//! and the server cannot differ.

use std::ops::RangeInclusive;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::catalog::Kind;
use crate::compose;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::library;
use crate::live;
use crate::outputs;
use crate::page;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::role;
use crate::role::Access;
use crate::row;
use crate::rules;
use crate::shell;
use crate::surface;
use crate::surface::Item;

#[path = "../recipes/block/templates/core.rs"]
mod placing;

/// The folder of the specs.
const FOLDER: &str = "blocks";

/// What a spec's file name ends in.
const SUFFIX: &str = ".block.toml";

/// The output that each part has one of: its place.
const PLACE: &str = "part";

/// The outputs an app with no part does without.
const OF_PARTS: [&str; 2] = ["when", "answer"];

/// The seconds between two readings of a block: each asks for its page again.
const CLOCK: RangeInclusive<u32> = 5..=3600;

/// The pixels that are held for a block.
const HEIGHTS: RangeInclusive<u32> = 16..=2000;

/// The names a block cannot have: those of the recipe's own files.
const KEPT: [&str; 3] = ["Core", "Mod", "Parts"];

/// A block of the app.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Block {
    /// The block, in Pascal case.
    pub(crate) name: String,
    /// One line saying what it shows.
    about: String,
    /// The region it stands in.
    pub(crate) region: String,
    /// Its place in the region: under 0 is before what the page has there.
    #[serde(default)]
    pub(crate) weight: i64,
    /// The pages it stands on, by their routes or by the paths of their specs.
    pages: Vec<String>,
    /// Those of them it does not stand on.
    #[serde(default)]
    except: Vec<String>,
    /// Who sees it.
    access: Access,
    /// When it is read, if not with its page.
    load: Option<Load>,
    /// The pixels held for it until it is.
    height: Option<u32>,
    /// How often it is read again: `30s`.
    refresh: Option<String>,
    /// The entities whose writes read it again on every page that shows it.
    #[serde(default)]
    live: Vec<String>,
}

/// When a block that does not come with its page is read.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Load {
    /// Once the page is there.
    After,
    /// Once its place is seen.
    Visible,
}

impl Load {
    /// Its name in a spec.
    const fn name(self) -> &'static str {
        match self {
            Self::After => "after",
            Self::Visible => "visible",
        }
    }

    /// The one named `name`.
    fn named(name: &str) -> Option<Self> {
        [Self::After, Self::Visible]
            .into_iter()
            .find(|load| load.name() == name)
    }
}

/// What `ignibyte make:block` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The block, in Pascal case.
    pub(crate) name: &'given str,
    /// What it shows.
    pub(crate) about: &'given str,
    /// The region.
    pub(crate) region: &'given str,
    /// Each `--on`.
    pub(crate) pages: Vec<String>,
    /// Each `--except`.
    pub(crate) except: Vec<String>,
    /// `--access`; a signed-in user when left out.
    pub(crate) access: Option<&'given str>,
    /// `--weight`; 0 when left out.
    pub(crate) weight: Option<&'given str>,
    /// `--load`.
    pub(crate) load: Option<&'given str>,
    /// `--height`.
    pub(crate) height: Option<&'given str>,
    /// `--refresh`.
    pub(crate) refresh: Option<&'given str>,
    /// Each `--live`.
    pub(crate) live: Vec<String>,
    /// `--at`, the version of the first live block's migrations.
    pub(crate) at: Option<&'given str>,
}

/// What the templates are given of one block.
#[derive(Debug, Serialize)]
struct View {
    /// The name: `OpeningHours`.
    name: String,
    /// The name in snake case: `opening_hours`.
    file: String,
    /// The name in kebab case: `opening-hours`.
    kebab: String,
    /// What it shows.
    about: String,
    /// The spec's path.
    spec: String,
    /// Its patterns, as the items of a Rust slice.
    pages: String,
    /// Those it does not stand on, as the same.
    except: String,
    /// Whether it is for a signed-in user.
    signed: bool,
    /// The roles it is for, as a Rust slice; none when it is for more.
    roles: Option<String>,
    /// Whether it is asked for by itself.
    part: bool,
    /// What Tessera asks for it by: `aside/opening_hours`.
    target: String,
    /// When it is then read: `after` or `visible`.
    load: Option<&'static str>,
    /// The pixels held for it.
    height: Option<u32>,
    /// How often it is read again: `30s`.
    refresh: Option<String>,
    /// Whether it is live.
    live: bool,
    /// The entities whose writes read it again.
    topics: Vec<String>,
    /// What the link to it says.
    show: String,
    /// What is said when it could not be read.
    unread: String,
}

/// What the templates that declare every block are given.
#[derive(Debug, Serialize)]
struct Listing {
    /// The blocks, in their files' order.
    blocks: Vec<View>,
    /// Those that are asked for by themselves.
    parts: Vec<View>,
    /// Whether one is drawn with its page.
    plain: bool,
    /// Whether one is for roles.
    named: bool,
    /// Who reads the live ones; none when none is live.
    live: Option<Readers>,
}

/// Who reads an app's live blocks, which says whether the user is read for them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Readers {
    /// Anyone, so no user is asked after.
    Anyone,
    /// For one at least, a signed-in user, or a role.
    Signed,
}

impl Record for Block {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("block", &self.name, &self.about);
        if KEPT.contains(&self.name.as_str()) || rules::is_keyword(&rules::snake(&self.name)) {
            out.push(format!(
                "`{}` names a file that is not the block's",
                self.name
            ));
        }
        if self.pages.is_empty() {
            out.push("`pages` names no page; `\"*\"` is every one".to_owned());
        }
        for pattern in self.pages.iter().chain(&self.except) {
            let path = pattern.strip_suffix('*').unwrap_or(pattern);
            let is_whole = path.is_empty() || (path.starts_with('/') && !path.contains('*'));
            let is_ended = path.len() == pattern.len() || path.is_empty() || path.ends_with('/');
            let is_plain = path
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/-_{}:".contains(c));
            if pattern.is_empty() || !is_whole || !is_ended || !is_plain {
                out.push(format!(
                    "`{pattern}` is no page's: a path (`/vehicles/{{id}}`), a path that ends in \
                     `/*`, or `*`"
                ));
            }
        }
        out.extend(self.mistimed());
        out
    }
}

impl Block {
    /// The name of its component as a page has it.
    pub(crate) fn component(&self) -> String {
        format!("{}Block", self.name)
    }

    /// Whether it is asked for by itself: after its page, or again and again.
    pub(crate) const fn is_part(&self) -> bool {
        self.load.is_some() || self.refresh.is_some() || !self.live.is_empty()
    }

    /// The entities whose writes read it again.
    pub(crate) fn live(&self) -> &[String] {
        &self.live
    }

    /// What of when it is read is refused, one line each.
    fn mistimed(&self) -> Vec<String> {
        let mut out = Vec::new();
        match (self.load, self.height) {
            (Some(load), None) => out.push(format!(
                "`load = \"{}\"` needs a `height`, the pixels held for it until it is there",
                load.name()
            )),
            (None, Some(_)) => {
                out.push("`height` is held for a block with a `load`, and it has none".to_owned());
            }
            (Some(_), Some(height)) if !HEIGHTS.contains(&height) => out.push(format!(
                "`height = {height}` is not {} to {} pixels",
                HEIGHTS.start(),
                HEIGHTS.end()
            )),
            _ => {}
        }
        if let Some(clock) = &self.refresh {
            let seconds = clock.strip_suffix('s').and_then(|text| text.parse().ok());
            if !seconds.is_some_and(|seconds: u32| {
                CLOCK.contains(&seconds) && *clock == format!("{seconds}s")
            }) {
                out.push(format!(
                    "`refresh = \"{clock}\"` is not {}s to {}s: each asks for the page again",
                    CLOCK.start(),
                    CLOCK.end()
                ));
            }
        }
        out
    }

    /// The template of its component, and the macro in it.
    pub(crate) fn drawn(&self) -> (String, String) {
        let name = rules::snake(&self.name);
        (
            format!("components.blocks.{}", name.replace('_', "-")),
            name,
        )
    }

    /// It with each pattern by the route, as the server compares it: one that covers
    /// a page's path in its spec, of `paths`, names a row by its entity.
    fn routed(&self, paths: &[String]) -> Self {
        let by_route = |pattern: &String| {
            if paths.iter().any(|path| placing::covers(pattern, path)) {
                row::route(pattern)
            } else {
                pattern.clone()
            }
        };
        Self {
            pages: self.pages.iter().map(by_route).collect(),
            except: self.except.iter().map(by_route).collect(),
            ..self.clone()
        }
    }

    /// Whether it stands on the page whose route is `route`. It is asked of one that
    /// is [`Self::routed`].
    pub(crate) fn stands(&self, route: &str) -> bool {
        let pages: Vec<&str> = self.pages.iter().map(String::as_str).collect();
        let except: Vec<&str> = self.except.iter().map(String::as_str).collect();
        placing::stands(&pages, &except, route)
    }

    /// The spec's text, as `make:block` writes it.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\nregion = {}\nweight = {}\n{}{}access = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.about),
            entity::quote(&self.region),
            self.weight,
            entity::array("pages", &self.pages),
            entity::array("except", &self.except),
            self.access
        );
        if let Some(load) = self.load {
            out.push_str(&format!("load = {}\n", entity::quote(load.name())));
        }
        if let Some(height) = self.height {
            out.push_str(&format!("height = {height}\n"));
        }
        if let Some(refresh) = &self.refresh {
            out.push_str(&format!("refresh = {}\n", entity::quote(refresh)));
        }
        if !self.live.is_empty() {
            out.push_str(&entity::array("live", &self.live));
        }
        out
    }

    /// What the templates are given, when its spec is at `path`.
    fn view(&self, path: &str) -> View {
        let file = rules::snake(&self.name);
        let slice = |of: &[String]| {
            let held: Vec<String> = of.iter().map(|one| entity::quote(one)).collect();
            held.join(", ")
        };
        let called = rules::sentence(&file);
        View {
            part: self.is_part(),
            target: format!("{}/{file}", self.region),
            load: self.load.map(Load::name),
            height: self.height,
            refresh: self.refresh.clone(),
            live: !self.live.is_empty(),
            topics: self.live.clone(),
            show: format!("Show: {called}"),
            unread: format!("{called} could not be read."),
            name: self.name.clone(),
            kebab: file.replace('_', "-"),
            file,
            about: self.about.clone(),
            spec: path.to_owned(),
            pages: slice(&self.pages),
            except: slice(&self.except),
            signed: self.access != Access::Anyone,
            roles: self.access.rust(),
        }
    }

    /// What it, whose spec is at `path`, is refused for in an app with the
    /// `roles`, pages at the `routes`, and what a live part may read, `watched`.
    fn misplaced(
        &self,
        path: &str,
        roles: &[String],
        routes: &[String],
        watched: &[String],
    ) -> Vec<String> {
        let mut out = self.access.problems("access", roles);
        out.extend(live::unwatched(&self.live, watched));
        for pattern in self.pages.iter().chain(&self.except) {
            if !routes.iter().any(|route| placing::covers(pattern, route)) {
                out.push(format!(
                    "`{pattern}` matches no page of the app; its pages are at `{}`",
                    routes.join("`, `")
                ));
            }
        }
        if out.is_empty() && !routes.iter().any(|route| self.stands(route)) {
            out.push("`except` takes out every page `pages` names".to_owned());
        }
        out.into_iter()
            .map(|line| format!("{path}: {line}"))
            .collect()
    }
}

/// Whether the app at `root` has one.
///
/// # Errors
///
/// [`Error::Io`] when the folder cannot be read.
pub(crate) fn present(root: &Path) -> Result<bool, Error> {
    Ok(!engine::stems(&root.join(FOLDER), SUFFIX)?.is_empty())
}

/// The app's blocks as their specs have them, each with its spec's path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn all(root: &Path) -> Result<Vec<(String, Block)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// The app's blocks, their pages by route, each with its spec's path, in path order.
///
/// # Errors
///
/// What [`all`] and [`page::paths`] return.
pub(crate) fn placed(root: &Path) -> Result<Vec<(String, Block)>, Error> {
    Ok(routed(&all(root)?, &page::paths(root)?))
}

/// `blocks` with their pages by route, in an app whose pages' specs have the `paths`.
fn routed(blocks: &[(String, Block)], paths: &[String]) -> Vec<(String, Block)> {
    blocks
        .iter()
        .map(|(at, block)| (at.clone(), block.routed(paths)))
        .collect()
}

/// The routes of the app's pages, each once.
fn routes(root: &Path) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = surface::served(root)?
        .into_iter()
        .map(|one| one.uri)
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// `ignibyte make:block`: the block `given` describes, and the pages it stands
/// on with it in them.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused; [`Error::Refused`] when the app has no
/// shell or one of its files; [`Error::Drift`] when the app is behind its
/// specs already, whose changes are not this command's to write; and what
/// [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, whose layout a block stands in; run `ignibyte make:shell` first"
                .to_owned(),
        ));
    }
    let weight = given.weight.unwrap_or("0");
    let block = Block {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        region: given.region.to_owned(),
        weight: weight.parse().map_err(|_| {
            Error::Specs(vec![format!("`--weight {weight}` is not a whole number")])
        })?,
        pages: given.pages,
        except: given.except,
        access: given.access.map_or(Access::User, Access::parse),
        load: timed(given.load)?,
        height: given
            .height
            .map(|text| {
                text.parse().map_err(|_| {
                    Error::Specs(vec![format!("`--height {text}` is no number of pixels")])
                })
            })
            .transpose()?,
        refresh: given.refresh.map(str::to_owned),
        live: given.live,
    };
    let recipe = catalog::recipe("block")?;
    let file = rules::snake(&block.name);
    let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
    let mut problems = block.problems();
    let paths = page::paths(root)?;
    if problems.is_empty() {
        let block = block.routed(&paths);
        problems.extend(block.misplaced(
            &path,
            &role::names(root)?,
            &routes(root)?,
            &live::watched(root)?,
        ));
        problems.extend(unfit(root, &path, &block)?);
    }
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    entity::regenerate(root, Drops::Refused, None, Mode::Check)?;
    let mut blocks = all(root)?;
    let new = [(path, block)];
    let own: Vec<Planned> = plan(&new, &paths)?
        .into_iter()
        .filter(|one| one.kind == Kind::Seam)
        .collect();
    record::absent(root, &format!("make:block {}", given.name), &own)?;
    blocks.extend(new);
    blocks.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut out = engine::apply(root, &plan(&blocks, &paths)?, mode)?;
    if mode == Mode::Write {
        out.extend(entity::regenerate(root, Drops::Refused, given.at, mode)?);
    }
    Ok(out)
}

/// When the block is read that `--load <given>` is of.
fn timed(given: Option<&str>) -> Result<Option<Load>, Error> {
    given
        .map(|text| {
            Load::named(text).ok_or_else(|| {
                Error::Specs(vec![format!(
                    "`--load {text}` is neither `after` nor `visible`"
                )])
            })
        })
        .transpose()
}

/// A line for each page `block`, whose spec is at `path`, stands on whose
/// layout lets no page fill its region.
fn unfit(root: &Path, path: &str, block: &Block) -> Result<Vec<String>, Error> {
    let library = library::shelf(root)?;
    let mut out = Vec::new();
    for served in surface::served(root)? {
        let Some(page) = served.page.filter(|_| served.method == "GET") else {
            continue;
        };
        if !block.stands(&served.uri) {
            continue;
        }
        let file = format!("{}/{page}.html", compose::PAGES);
        let text = engine::read(&root.join(file))?.unwrap_or_default();
        let layout = compose::Told::of(root, &text)?.and_then(|told| told.layout);
        out.extend(
            library
                .unfilled(path, &block.region, layout.as_deref())
                .map(|line| format!("`{}`: {line}", served.uri)),
        );
    }
    Ok(out)
}

/// What `regenerate` writes for the app's blocks.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let (blocks, paths) = (all(root)?, page::paths(root)?);
    let mut planned = plan(&blocks, &paths)?;
    let blocks = routed(&blocks, &paths);
    // An app that had a part has the files of them, and they are then empty.
    if blocks.iter().any(|(_, block)| block.is_part()) {
        planned.extend(parts(&blocks)?);
    } else {
        for one in parts(&blocks)? {
            if engine::holds(root, &one)? {
                planned.push(one);
            }
        }
    }
    let mut had = !blocks.is_empty();
    for one in &planned {
        had = had || engine::holds(root, one)?;
    }
    // With the last block gone, what declared them is rewritten empty, and an
    // app that never had one is left alone.
    if !had {
        return Ok(Vec::new());
    }
    let (roles, routes, watched) = (role::names(root)?, routes(root)?, live::watched(root)?);
    let problems: Vec<String> = blocks
        .iter()
        .flat_map(|(path, block)| block.misplaced(path, &roles, &routes, &watched))
        .collect();
    if problems.is_empty() {
        Ok(planned)
    } else {
        Err(Error::Specs(problems))
    }
}

/// The app's blocks as the surface names them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, block)| {
            (
                "block",
                Item {
                    name: block.name,
                    about: Some(block.about),
                    regions: vec![block.region],
                    pages: block.pages,
                    live: block.live,
                    path,
                    ..Item::default()
                },
            )
        })
        .collect())
}

/// Everything the recipe writes for `blocks`, in an app whose pages' specs have the
/// `paths`: each spec in its author's words, and the rest by route.
fn plan(blocks: &[(String, Block)], paths: &[String]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("block")?;
    let routed = routed(blocks, paths);
    let mut out = Vec::new();
    // The live parts' outputs are `live`'s to plan.
    let own = recipe
        .outputs
        .iter()
        .filter(|output| !output.id.starts_with(live::OUTPUTS));
    for output in own {
        match output.kind {
            Kind::Seam if output.template.is_none() => {
                out.extend(blocks.iter().map(|(path, block)| Planned {
                    path: path.clone(),
                    kind: output.kind,
                    recipe: recipe.id.clone(),
                    text: block.text(),
                    region: None,
                    anchor: None,
                }));
            }
            Kind::Seam => {
                for (path, block) in &routed {
                    let view = block.view(path);
                    let names = [("file", view.file.as_str()), ("kebab", view.kebab.as_str())];
                    out.push(outputs::rendered(&recipe, output, &names, &view)?);
                }
            }
            Kind::Wire => out.push(outputs::planned(&recipe, output)?),
            Kind::Generated | Kind::Region | Kind::Once => {
                if output.id == PLACE {
                    for (path, block) in routed.iter().filter(|(_, block)| block.is_part()) {
                        let view = block.view(path);
                        let names = [("kebab", view.kebab.as_str())];
                        out.push(outputs::rendered(&recipe, output, &names, &view)?);
                    }
                } else if !OF_PARTS.contains(&output.id.as_str()) {
                    out.push(outputs::rendered(&recipe, output, &[], &listed(&routed))?);
                }
            }
        }
    }
    Ok(out)
}

/// The templates of the parts among `blocks`.
fn parts(blocks: &[(String, Block)]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("block")?;
    OF_PARTS
        .iter()
        .map(|id| outputs::rendered(&recipe, recipe.output(id)?, &[], &listed(blocks)))
        .collect()
}

/// What the templates that declare every one of `blocks` are given.
fn listed(blocks: &[(String, Block)]) -> Listing {
    let views = |is_wanted: fn(&Block) -> bool| {
        blocks
            .iter()
            .filter(|(_, block)| is_wanted(block))
            .map(|(path, block)| block.view(path))
            .collect()
    };
    Listing {
        named: blocks
            .iter()
            .any(|(_, block)| block.access.rust().is_some()),
        live: blocks
            .iter()
            .filter(|(_, block)| !block.live.is_empty())
            .map(|(_, block)| {
                if block.access == Access::Anyone {
                    Readers::Anyone
                } else {
                    Readers::Signed
                }
            })
            .max_by_key(|readers| *readers == Readers::Signed),
        plain: blocks.iter().any(|(_, block)| !block.is_part()),
        parts: views(Block::is_part),
        blocks: views(|_| true),
    }
}
