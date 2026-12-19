//! A composed page: the components its spec puts in each region of its
//! layout, and the template that says the same. The spec holds no code and no
//! markup. What a page needs that no component does is a component of its own,
//! which `ignibyte make:component` begins.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

use ignibyte_views::call;
use ignibyte_views::call::Call;
use ignibyte_views::component::Declaration;
use ignibyte_views::layout::MAIN;
use rustal_wf::digest;
use serde::Deserialize;
use toml::Table;
use toml::Value;

use crate::block;
use crate::catalog::Kind;
use crate::engine;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;
use crate::row;

/// The name of the app's own layout, which a page that names none has.
pub(crate) const APP: &str = "App";

/// The layout's prop that is the page's `title`.
const TITLE: &str = "title";

/// The prop that is what a component says, when it has one.
const TEXT: &str = "text";

/// What offers the actions on a row, and the region of the row's page it stands in.
const ACTIONS: (&str, &str) = ("RowActions", "actions");

/// The component that offers a dashboard's exports, and the region it stands in.
const EXPORTS: (&str, &str) = ("ExportForms", "actions");

/// The folder of the pages' templates.
pub(crate) const PAGES: &str = "resources/views/pages";

/// What a template's file name ends in.
const SUFFIX: &str = ".html";

/// What a file of Ignibyte's holds, and one written by hand does not.
const MARK: &str = "@generated";

/// The widest line of an app's files: `printWidth` of its `vite.config.ts`.
const WIDTH: usize = 120;

/// What kind of page it is: what its `main` region must hold.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Template {
    /// Rows, in a `ListView`.
    List,
    /// One row, in a `DetailView`.
    Detail,
    /// A form, in a `FormView`.
    Form,
    /// Anything.
    Plain,
}

impl Template {
    /// Its name in a spec.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Detail => "detail",
            Self::Form => "form",
            Self::Plain => "plain",
        }
    }

    /// The component its `main` region must hold.
    const fn holds(self) -> Option<&'static str> {
        match self {
            Self::List => Some("ListView"),
            Self::Detail => Some("DetailView"),
            Self::Form => Some("FormView"),
            Self::Plain => None,
        }
    }
}

/// One component of a page, with what it is given and what stands in it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Block {
    /// The component.
    pub(crate) component: String,
    /// Its props, in order.
    #[serde(default)]
    pub(crate) props: Table,
    /// The text in it.
    pub(crate) text: Option<String>,
    /// The components in it.
    #[serde(default)]
    pub(crate) holds: Vec<Block>,
}

/// The composition of a page, as its spec gives it.
#[derive(Clone, Debug)]
pub(crate) struct Composed<'spec> {
    /// What kind of page it is.
    pub(crate) template: Template,
    /// The layout's name; the app's when left out.
    pub(crate) layout: Option<&'spec str>,
    /// The page's title.
    pub(crate) title: &'spec Value,
    /// The layout's other props.
    pub(crate) frame: &'spec Table,
    /// The components of each region.
    pub(crate) regions: &'spec Regions,
}

/// The components of each region, by its name.
pub(crate) type Regions = BTreeMap<String, Vec<Block>>;

/// A component or a layout a page may have.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    /// Its template, as `components.ui.page-header`.
    pub(crate) template: String,
    /// What it says it may be given.
    pub(crate) declared: Declaration,
    /// The regions a layout's markup has, `main` first.
    pub(crate) marked: Vec<String>,
}

/// The library a page is held to.
#[derive(Debug, Default)]
pub(crate) struct Library {
    /// Each component, by its name in Pascal case.
    pub(crate) components: BTreeMap<String, Part>,
    /// Each layout, by its name in Pascal case.
    pub(crate) layouts: BTreeMap<String, Part>,
    /// The app's blocks, each with its spec's path, the lightest first.
    pub(crate) blocks: Vec<(String, block::Block)>,
    /// The routes of the rows' pages that offer an action: `/vehicles/{id}`.
    pub(crate) acted: Vec<String>,
    /// The paths of the dashboards that offer an export: `/dashboard`.
    pub(crate) exported: Vec<String>,
}

impl Library {
    /// Why no page with the layout `layout`, the app's when none is named, may
    /// have the block whose spec is at `spec` in `region`; none when it may.
    pub(crate) fn unfilled(
        &self,
        spec: &str,
        region: &str,
        layout: Option<&str>,
    ) -> Option<String> {
        let layout = layout.unwrap_or(APP);
        // A layout there is none of is the page's own fault to be told.
        let part = self.layouts.get(layout)?;
        (part.declared.region(region).is_none()).then(|| {
            format!(
                "{spec} puts its block in `{region}`, and the layout `{layout}` of this page lets a \
                 page fill {}; give the block another `region`, or leave the page out with \
                 `except`",
                fillable(&part.declared)
            )
        })
    }

    /// The components of each region of the page whose route is `route`: its
    /// own, `regions`, and each block that stands on it.
    ///
    /// # Errors
    ///
    /// A line for each block the page cannot have, and for each its own spec
    /// names.
    fn placed(
        &self,
        route: Option<&str>,
        layout: Option<&str>,
        regions: &Regions,
    ) -> Result<Regions, Vec<String>> {
        let mut out = regions.clone();
        let mut faults = Vec::new();
        let mut held = Vec::new();
        for one in regions.values().flatten() {
            one.names(&mut held);
        }
        // A row's page names its parameter by what it holds: `/cars/{vehicle}`.
        let is_acted = |route: &str| self.acted.contains(&row::route(route));
        // The app may have put it in another place of the page.
        if route.is_some_and(is_acted) && !held.contains(&ACTIONS.0) {
            let placed = Block::new(ACTIONS.0, vec![("row", from("row"))]);
            out.entry(ACTIONS.1.to_owned())
                .or_default()
                .insert(0, placed);
        }
        let is_exported = |route: &str| self.exported.iter().any(|one| one == route);
        if route.is_some_and(is_exported) && !held.contains(&EXPORTS.0) {
            let placed = Block::new(EXPORTS.0, vec![("panels", from("panels"))]);
            out.entry(EXPORTS.1.to_owned()).or_default().push(placed);
        }
        for (spec, block) in &self.blocks {
            let name = block.component();
            if held.contains(&name.as_str()) {
                faults.push(format!(
                    "`{name}` is the block of {spec}, which says where it stands; take it out here, \
                     and name this page in its `pages`"
                ));
            }
            if !route.is_some_and(|route| block.stands(route)) {
                continue;
            }
            if let Some(fault) = self.unfilled(spec, &block.region, layout) {
                faults.push(fault);
                continue;
            }
            let placed = Block::new(&name, Vec::new());
            let region = out.entry(block.region.clone()).or_default();
            if block.weight < 0 {
                // Before the page's own, after the blocks already put there.
                let own = regions.get(&block.region).map_or(0, Vec::len);
                region.insert(region.len().saturating_sub(own), placed);
            } else {
                region.push(placed);
            }
        }
        if faults.is_empty() {
            Ok(out)
        } else {
            Err(faults)
        }
    }
}

/// The regions `declared` lets a page fill, as a sentence names them.
fn fillable(declared: &Declaration) -> String {
    let names: Vec<&str> = declared
        .regions
        .iter()
        .map(|region| region.name.as_str())
        .collect();
    format!("`{}`", names.join("`, `"))
}

/// Where a page's file comes from, which its first line says.
#[derive(Debug)]
pub(crate) struct Stamp<'spec> {
    /// The command that makes it.
    pub(crate) command: &'spec str,
    /// The recipe.
    pub(crate) recipe: &'spec str,
    /// The spec's path.
    pub(crate) spec: &'spec str,
    /// The spec's SHA-256.
    pub(crate) hash: &'spec str,
}

/// The template of a page, composed as `page` says.
///
/// # Errors
///
/// One line for each thing the spec names that is not there, or leaves out
/// that must be.
pub(crate) fn page(
    page: &Composed<'_>,
    library: &Library,
    stamp: &Stamp<'_>,
) -> Result<String, Vec<String>> {
    let wanted = page.layout.unwrap_or(APP);
    let Some(layout) = library.layouts.get(wanted) else {
        return Err(vec![format!(
            "there is no layout `{wanted}`; `ignibyte make:layout {wanted} …` makes one"
        )]);
    };
    let mut writer = Writer {
        library,
        imports: BTreeMap::new(),
        read: BTreeSet::new(),
        faults: Vec::new(),
    };
    writer.regions(page.regions, wanted, &layout.declared);
    writer.faults.extend(unheld(page));
    let sets = writer.frame(page, wanted, &layout.declared);
    let mut body = String::new();
    for region in &layout.declared.regions {
        let name = &region.name;
        let Some(blocks) = page.regions.get(name).filter(|all| !all.is_empty()) else {
            continue;
        };
        body.push_str(&format!("{{% block {name} %}}\n"));
        writer.blocks(&format!("region `{name}`"), blocks, 0, &mut body);
        body.push_str("{% endblock %}\n");
    }
    let hidden = writer
        .imports
        .values()
        .filter(|name| writer.read.contains(*name));
    let hidden: Vec<String> = hidden
        .map(|name| {
            format!(
                "`{name}` is a value the page reads and a component it draws; give the value another \
                 name in the handler"
            )
        })
        .collect();
    writer.faults.extend(hidden);
    if !writer.faults.is_empty() {
        return Err(writer.faults);
    }
    let Stamp {
        command,
        recipe,
        spec,
        hash,
    } = stamp;
    let imports: String = writer
        .imports
        .iter()
        .map(|(template, name)| format!("{{% from \"{template}\" import {name} %}}\n"))
        .collect();
    Ok(format!(
        "{{# @generated by `{command}` (recipe `{recipe}`) from `{spec}`. Never edit this file: \
         change the spec, and `ignibyte regenerate` rewrites it. The spec is {hash}. -#}}\n\
         {{% extends \"{}\" %}}\n{imports}{sets}{body}",
        layout.template
    ))
}

/// Why the `main` region of `page` is not what its template holds; none when it
/// is, or is empty, which is another fault.
fn unheld(page: &Composed<'_>) -> Option<String> {
    let wanted = page.template.holds()?;
    let main = page.regions.get(MAIN).filter(|main| !main.is_empty())?;
    let mut held = Vec::new();
    for one in main {
        one.names(&mut held);
    }
    (!held.contains(&wanted)).then(|| {
        format!(
            "region `{MAIN}`: the template `{}` holds a `{wanted}`, and it has none; a page of any \
             components is `plain`",
            page.template.name()
        )
    })
}

/// The writing of one page.
struct Writer<'page> {
    /// The library.
    library: &'page Library,
    /// The macro it imports from each template.
    imports: BTreeMap<String, String>,
    /// The first name of each value it reads.
    read: BTreeSet<String>,
    /// What of the spec is refused so far.
    faults: Vec<String>,
}

impl Writer<'_> {
    /// Refuses a region the layout `named` does not let a page fill, and a
    /// required one left empty.
    fn regions(&mut self, regions: &Regions, named: &str, declared: &Declaration) {
        for name in regions.keys() {
            if declared.region(name).is_none() {
                self.faults.push(format!(
                    "region `{name}`: the layout `{named}` has no such region for a page to fill; \
                     it has {}",
                    fillable(declared)
                ));
            }
        }
        for region in declared.regions.iter().filter(|region| region.is_required) {
            if regions.get(&region.name).is_none_or(Vec::is_empty) {
                self.faults.push(format!(
                    "region `{}`: the layout `{named}` requires it, and it is empty",
                    region.name
                ));
            }
        }
    }

    /// What the page sets for its layout: its title, and the layout's props of
    /// its `[frame]`.
    fn frame(&mut self, page: &Composed<'_>, named: &str, declared: &Declaration) -> String {
        let title = self.value("`title`", page.title);
        let mut out = format!("{{% set {TITLE} = {title} %}}\n");
        for (name, value) in page.frame {
            let place = format!("`frame.{name}`");
            let Some(prop) = declared.prop(name).filter(|_| name != TITLE) else {
                self.faults.push(format!(
                    "{place}: the layout `{named}` takes no such prop from `[frame]`"
                ));
                continue;
            };
            let value = self.value(&place, value);
            if let Some(why) = call::refused(prop, &value) {
                self.faults.push(format!("{place}: {why}"));
            }
            out.push_str(&format!("{{% set {name} = {value} %}}\n"));
        }
        for prop in &declared.props {
            let is_set = prop.name == TITLE || page.frame.contains_key(&prop.name);
            if prop.default.is_none() && !is_set {
                self.faults.push(format!(
                    "the layout `{named}` needs `frame.{}`: {}",
                    prop.name, prop.about
                ));
            }
        }
        out
    }

    /// Adds `blocks`, which stand at `place`, to `out`, `depth` levels in.
    fn blocks(&mut self, place: &str, blocks: &[Block], depth: usize, out: &mut String) {
        for (nth, block) in blocks.iter().enumerate() {
            let place = format!("{place}, component {} `{}`", nth + 1, block.component);
            self.block(&place, block, depth, out);
        }
    }

    /// Adds `block`, which is at `place`, to `out`, `depth` levels in.
    fn block(&mut self, place: &str, block: &Block, depth: usize, out: &mut String) {
        let at = "    ".repeat(depth);
        let placed = self
            .library
            .blocks
            .iter()
            .find(|(_, placed)| placed.component() == block.component);
        if let Some((_, part)) = placed.filter(|(_, placed)| placed.is_part()) {
            let (_, name) = part.drawn();
            let drawn = format!("{name}_part");
            out.push_str(&format!(
                "{at}{{% if blocks.{name} is defined %}}{{{{ {drawn}(blocks.{name}) }}}}{{% endif %}}\n"
            ));
            let place = format!("components.parts.{}", name.replace('_', "-"));
            self.imports.insert(place, format!("{name} as {drawn}"));
            return;
        }
        if let Some((_, placed)) = placed {
            let (template, name) = placed.drawn();
            let drawn = format!("{name}_block");
            // One that draws nothing leaves nothing, so its region stays hidden.
            out.push_str(&format!(
                "{at}{{% if blocks.{name} is defined %}}{{% set shown = {drawn}(blocks.{name}) %}}\
                 {{% if shown|trim %}}<div data-block=\"{name}\" class=\"contents\">{{{{ shown }}}}\
                 </div>{{% endif %}}{{% endif %}}\n"
            ));
            // A component may have the block's own name.
            self.imports.insert(template, format!("{name} as {drawn}"));
            return;
        }
        let Some(part) = self.library.components.get(&block.component) else {
            self.faults.push(format!(
                "{place}: the app has no such component; `ignibyte find` says what it has, and \
                 `ignibyte make:component {} --about …` begins one",
                block.component
            ));
            return;
        };
        let Part {
            template, declared, ..
        } = part;
        let name = template
            .rsplit('.')
            .next()
            .unwrap_or(template)
            .replace('-', "_");
        self.imports.insert(template.clone(), name.clone());
        self.held(place, block, declared);
        let says = block.text.as_ref().map(|text| self.text(place, text));
        let mut given: Vec<(Option<String>, String)> = Vec::new();
        let is_prop = declared.prop(TEXT).is_some();
        if let Some(says) = says.clone().filter(|_| is_prop) {
            let is_first = declared.props.first().is_some_and(|prop| prop.name == TEXT);
            given.push(((!is_first).then(|| TEXT.to_owned()), says));
        }
        for (key, value) in &block.props {
            let value = self.value(&format!("{place}, `{key}`"), value);
            given.push((Some(key.clone()), value));
        }
        let call = Call {
            template: template.clone(),
            name: name.clone(),
            line: 0,
            is_filled: declared.slot.is_some(),
            given,
        };
        let mistakes = call::mistakes(&call, declared);
        self.faults
            .extend(mistakes.into_iter().map(|line| format!("{place}: {line}")));
        let given: Vec<String> = call
            .given
            .iter()
            .map(|(key, value)| match key {
                Some(key) => format!("{key}={value}"),
                None => value.clone(),
            })
            .collect();
        let given = given.join(", ");
        if declared.slot.is_none() {
            out.push_str(&format!("{at}{{{{ {name}({given}) }}}}\n"));
            return;
        }
        out.push_str(&format!("{at}{{% call {name}({given}) %}}\n"));
        if let Some(says) = says.filter(|_| !is_prop) {
            out.push_str(&format!("{at}    {{{{ {says} }}}}\n"));
        }
        self.blocks(place, &block.holds, depth + 1, out);
        out.push_str(&format!("{at}{{% endcall %}}\n"));
    }

    /// Refuses what `block` holds when a component that `declared` its props and
    /// its slot so cannot hold it.
    fn held(&mut self, place: &str, block: &Block, declared: &Declaration) {
        let has_slot = declared.slot.is_some();
        let says = declared.prop(TEXT).is_some();
        if block.text.is_some() && !block.holds.is_empty() && !says {
            self.faults.push(format!(
                "{place}: it has both `text` and `holds`; give it one"
            ));
        }
        if block.text.is_some() && block.props.contains_key(TEXT) {
            self.faults
                .push(format!("{place}: it is given `text` twice"));
        }
        if block.text.is_some() && !has_slot && !says {
            self.faults.push(format!("{place}: it says no `text`"));
        }
        if !block.holds.is_empty() && !has_slot {
            self.faults
                .push(format!("{place}: nothing can stand in it"));
        }
    }

    /// `value`, of what is at `place`, as a template writes it.
    fn value(&mut self, place: &str, value: &Value) -> String {
        match value {
            Value::Boolean(flag) => flag.to_string(),
            Value::Integer(number) => number.to_string(),
            Value::Float(number) => number.to_string(),
            Value::String(text) => self.text(place, text),
            Value::Array(all) => {
                let held: Vec<String> = all.iter().map(|one| self.value(place, one)).collect();
                format!("[{}]", held.join(", "))
            }
            Value::Table(table) => {
                if let (1, Some(Value::String(from))) = (table.len(), table.get("from")) {
                    return self.path(place, from);
                }
                let held: Vec<String> = table
                    .iter()
                    .map(|(key, one)| format!("{}: {}", quoted(key), self.value(place, one)))
                    .collect();
                format!("{{{}}}", held.join(", "))
            }
            Value::Datetime(_) => {
                self.faults
                    .push(format!("{place}: a moment is given as a string"));
                String::new()
            }
        }
    }

    /// `text` as a template writes it: a string, joined with the value each name
    /// in braces stands for.
    fn text(&mut self, place: &str, text: &str) -> String {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            let Some((name, then)) = after.split_once('}') else {
                break;
            };
            if !before.is_empty() {
                out.push(quoted(before));
            }
            out.push(self.path(place, name));
            rest = then;
        }
        if rest.contains(['{', '}']) {
            self.faults.push(format!(
                "{place}: `{text}` has a brace with no partner; `{{name}}` is a value the page is \
                 given"
            ));
        }
        if !rest.is_empty() || out.is_empty() {
            out.push(quoted(rest));
        }
        out.join(" ~ ")
    }

    /// The value `from` names: a name the page is given, and the names in it
    /// with `.` between. That the page is given it, the `views` check holds.
    fn path(&mut self, place: &str, from: &str) -> String {
        let is_name = |step: &str| {
            step.starts_with(|c: char| c.is_ascii_alphabetic())
                && step.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        if !from.split('.').all(is_name) {
            self.faults.push(format!(
                "{place}: `{from}` names no value: it is a name the page is given, and names in it \
                 with `.` between"
            ));
        }
        let first = from.split('.').next().unwrap_or(from);
        self.read.insert(first.to_owned());
        from.to_owned()
    }
}

/// `text` as a string of a template.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            _ => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// The spec of a page whose route is its recipe's: a crud's, or the shell's.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixed {
    /// What kind of page it is.
    template: Template,
    /// The layout's name.
    layout: Option<String>,
    /// The page's title.
    title: Value,
    /// The layout's other props.
    #[serde(default)]
    frame: Table,
    /// The components of each region.
    regions: Regions,
}

/// A page to write: its recipe's command and output.
#[derive(Debug)]
pub(crate) struct Target<'page> {
    /// The command that makes it, as its first line says.
    pub(crate) command: &'page str,
    /// Its recipe.
    pub(crate) recipe: &'page str,
    /// Its path in the app.
    pub(crate) path: String,
    /// The route that shows it, as `/vehicles/{id}`; none for the page an error
    /// is drawn on.
    pub(crate) route: Option<&'page str>,
}

/// A page composed: its template, and the layout it stands in.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    /// Its template.
    pub(crate) planned: Planned,
    /// Its layout's name, when it is not the app's.
    pub(crate) layout: Option<String>,
}

/// The page `target` of a recipe that has its route, composed as `spec`
/// says, or as the app has edited it.
///
/// # Errors
///
/// [`Error::Specs`] for a spec that is refused, and what [`file()`] returns.
pub(crate) fn fixed(
    root: &Path,
    spec: &Planned,
    target: Target<'_>,
    library: &Library,
) -> Result<Made, Error> {
    let text = engine::read(&root.join(&spec.path))?.unwrap_or_else(|| spec.text.clone());
    let fixed: Fixed = toml::from_str(&text)
        .map_err(|error| Error::Specs(vec![format!("{}: {}", spec.path, error.message())]))?;
    let composed = Composed {
        template: fixed.template,
        layout: fixed.layout.as_deref(),
        title: &fixed.title,
        frame: &fixed.frame,
        regions: &fixed.regions,
    };
    file(root, &spec.path, &text, &composed, target, library)
}

/// The template of `target`, composed as the spec at `spec`, whose text is
/// `text`, says.
///
/// # Errors
///
/// [`Error::Specs`] with each line [`page`] refuses, [`Error::Refused`] when
/// the app has a page there that nobody composed, and [`Error::Io`] when it
/// cannot be read.
pub(crate) fn file(
    root: &Path,
    spec: &str,
    text: &str,
    composed: &Composed<'_>,
    target: Target<'_>,
    library: &Library,
) -> Result<Made, Error> {
    if engine::read(&root.join(&target.path))?.is_some_and(|text| !text.contains(MARK)) {
        return Err(Error::Refused(format!(
            "`{}` was written by hand, and a page is composed by `{spec}`. Put its components \
             in that spec's regions, and what no component does in one of the app's \
             (`ignibyte make:component`); then remove the file, and `ignibyte regenerate` \
             writes it",
            target.path
        )));
    }
    let refused = |faults: Vec<String>| {
        let lines = faults.into_iter().map(|fault| format!("{spec}: {fault}"));
        Error::Specs(lines.collect())
    };
    let regions = library
        .placed(target.route, composed.layout, composed.regions)
        .map_err(refused)?;
    let composed = &Composed {
        regions: &regions,
        ..composed.clone()
    };
    let stamp = Stamp {
        command: target.command,
        recipe: target.recipe,
        spec,
        hash: &digest(text),
    };
    let text = page(composed, library, &stamp).map_err(refused)?;
    Ok(Made {
        planned: Planned {
            path: target.path,
            kind: Kind::Generated,
            recipe: target.recipe.to_owned(),
            text,
            region: None,
            anchor: None,
        },
        layout: composed
            .layout
            .filter(|name| *name != APP)
            .map(str::to_owned),
    })
}

/// The name of the page whose template is at `path`, as `auth/sign-in`; none
/// for a file that is no page.
pub(crate) fn named(path: &str) -> Option<&str> {
    path.strip_prefix(PAGES)?
        .strip_prefix('/')?
        .strip_suffix(SUFFIX)
}

/// What a page is made of, for the surface.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Told {
    /// Its template.
    pub(crate) template: Option<String>,
    /// Its layout, when it is not the app's.
    pub(crate) layout: Option<String>,
    /// The components of each region.
    regions: Regions,
}

impl Told {
    /// What the page whose template is `page` is made of, as the spec its first
    /// line names says; none for a page no spec composed.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when the spec is not read, and [`Error::Io`].
    pub(crate) fn of(root: &Path, page: &str) -> Result<Option<Self>, Error> {
        let first = page.lines().next().unwrap_or_default();
        let Some((spec, _)) = first
            .split_once(" from `")
            .and_then(|(_, rest)| rest.split_once("`."))
        else {
            return Ok(None);
        };
        let text = engine::read(&root.join(spec))?.unwrap_or_default();
        toml::from_str(&text)
            .map(Some)
            .map_err(|error| Error::Specs(vec![format!("{spec}: {}", error.message())]))
    }

    /// Each region with the components in it, each component once, in order:
    /// `main: Card, Text`.
    pub(crate) fn regions(&self) -> Vec<String> {
        self.regions
            .iter()
            .map(|(region, blocks)| {
                let mut all = Vec::new();
                for block in blocks {
                    block.names(&mut all);
                }
                let mut once: Vec<&str> = Vec::new();
                for name in all {
                    if !once.contains(&name) {
                        once.push(name);
                    }
                }
                format!("{region}: {}", once.join(", "))
            })
            .collect()
    }
}

impl Block {
    /// The component `name` with `props`.
    pub(crate) fn new(name: &str, props: Vec<(&str, Value)>) -> Self {
        Self {
            component: name.to_owned(),
            props: props
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
            text: None,
            holds: Vec::new(),
        }
    }

    /// With `text` in it.
    pub(crate) fn saying(mut self, text: &str) -> Self {
        self.text = Some(text.to_owned());
        self
    }

    /// With `blocks` in it.
    pub(crate) fn holding(mut self, blocks: Vec<Self>) -> Self {
        self.holds = blocks;
        self
    }

    /// The names of it and of what it holds, in order.
    pub(crate) fn names<'block>(&'block self, out: &mut Vec<&'block str>) {
        out.push(&self.component);
        for block in &self.holds {
            block.names(out);
        }
    }

    /// Adds the block to `out` as an item of the array of tables `at`.
    fn write(&self, at: &str, out: &mut String) {
        out.push_str(&format!(
            "\n[[{at}]]\ncomponent = {}\n",
            entity::quote(&self.component)
        ));
        if !self.props.is_empty() {
            out.push_str(&line("props", &Value::Table(self.props.clone())));
        }
        if let Some(text) = &self.text {
            out.push_str(&format!("text = {}\n", entity::quote(text)));
        }
        for block in &self.holds {
            block.write(&format!("{at}.holds"), out);
        }
    }
}

/// `regions` as a spec has them, `main` last.
pub(crate) fn written(regions: &Regions) -> String {
    let mut out = String::new();
    let (main, others): (Vec<_>, Vec<_>) = regions.iter().partition(|(name, _)| *name == MAIN);
    for (name, blocks) in others.into_iter().chain(main) {
        for block in blocks {
            block.write(&format!("regions.{name}"), &mut out);
        }
    }
    out
}

/// The value the page is given as `name`.
pub(crate) fn from(name: &str) -> Value {
    Value::Table(Table::from_iter([(
        "from".to_owned(),
        Value::String(name.to_owned()),
    )]))
}

/// `value` as TOML, the line of `key`: as the app's formatter lays it out, so
/// that formatting a spec does not change it.
pub(crate) fn line(key: &str, value: &Value) -> String {
    let lead = format!("{key} = ");
    let flat = toml(value);
    let laid = if lead.chars().count() + flat.chars().count() <= WIDTH {
        flat
    } else {
        parted(value, 0)
    };
    format!("{lead}{laid}\n")
}

/// `value`, `depth` levels in, with each item of its arrays on a line of its
/// own: of every one of them, however short, once one line cannot hold it all.
fn parted(value: &Value, depth: usize) -> String {
    match value {
        Value::Array(all) => {
            let indent = "    ".repeat(depth);
            let mut out = "[\n".to_owned();
            for one in all {
                out.push_str(&format!("{indent}    {},\n", parted(one, depth + 1)));
            }
            format!("{out}{indent}]")
        }
        Value::Table(table) => {
            let held: Vec<String> = table
                .iter()
                .map(|(name, value)| format!("{name} = {}", parted(value, depth)))
                .collect();
            format!("{{ {} }}", held.join(", "))
        }
        _ => toml(value),
    }
}

/// `value` as TOML on one line.
fn toml(value: &Value) -> String {
    match value {
        Value::String(text) => entity::quote(text),
        Value::Table(table) => inline(table),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Boolean(flag) => flag.to_string(),
        Value::Datetime(moment) => moment.to_string(),
        Value::Array(all) => {
            let held: Vec<String> = all.iter().map(toml).collect();
            format!("[{}]", held.join(", "))
        }
    }
}

/// `table` as a TOML table on one line.
fn inline(table: &Table) -> String {
    let held: Vec<String> = table
        .iter()
        .map(|(name, value)| format!("{name} = {}", toml(value)))
        .collect();
    format!("{{ {} }}", held.join(", "))
}
