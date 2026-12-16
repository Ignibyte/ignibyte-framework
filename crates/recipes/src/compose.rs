//! A composed page: the components its spec puts in each region of its
//! layout, and the React file that says the same. The spec holds no code.
//! What a page needs that no component does is a component of its own, which
//! `ignibyte make:component` begins.
//!
//! The file is laid out as the app's formatter lays it out, so it is the same
//! bytes before and after, and `regenerate --check` needs no npm.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

use ignibyte_vibe::Takes;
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
use crate::icons;
use crate::rules;

/// The name of the app's own layout, which a page that names none has.
const APP: &str = "App";

/// The region every layout has: what stands in the layout itself.
const MAIN: &str = "main";

/// The module of Inertia's own component.
const INERTIA: &str = "@inertiajs/react";

/// What a file of Ignibyte's holds, and one written by hand does not.
const MARK: &str = "@generated";

/// What a page may not give a component: the page rules refuse both.
const STYLED: [&str; 2] = ["className", "style"];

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
    /// The layout's name, without the word; the app's when left out.
    pub(crate) layout: Option<&'spec str>,
    /// The page's title.
    pub(crate) title: &'spec Value,
    /// The layout's other props.
    pub(crate) frame: &'spec Table,
    /// What a plain page is given, each name with its type.
    pub(crate) given: &'spec Table,
    /// The components of each region.
    pub(crate) regions: &'spec Regions,
}

/// The components of each region, by its name.
pub(crate) type Regions = BTreeMap<String, Vec<Block>>;

/// The library a page is held to.
#[derive(Debug, Default)]
pub(crate) struct Library {
    /// Each component, with its module and what it takes.
    pub(crate) components: BTreeMap<String, (String, Takes)>,
    /// Each layout by its name without the word, with its module, what it
    /// takes and the names of its regions.
    pub(crate) layouts: BTreeMap<String, (String, Takes, Vec<String>)>,
    /// The app's blocks, each with its spec's path, the lightest first.
    pub(crate) blocks: Vec<(String, block::Block)>,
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
        let (_, takes, regions) = self.layouts.get(layout)?;
        let can: Vec<&str> = regions
            .iter()
            .map(String::as_str)
            .filter(|name| *name == MAIN || takes.props.contains_key(*name))
            .collect();
        (!can.contains(&region)).then(|| {
            format!(
                "{spec} puts its block in `{region}`, and the layout `{layout}` of this page lets a \
                 page fill `{}`; give the block another `region`, or leave the page out with \
                 `except`",
                can.join("`, `")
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
                let after = self
                    .blocks
                    .iter()
                    .filter(|(_, other)| {
                        other.weight >= 0
                            && other.region == block.region
                            && region.iter().any(|one| one.component == other.component())
                    })
                    .count();
                region.insert(region.len().saturating_sub(own + after), placed);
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

/// What a page's recipe gives it.
#[derive(Debug, Default)]
pub(crate) struct Scope {
    /// The generated file beside it: its module, and what a page may use of
    /// it.
    pub(crate) half: Option<(String, Vec<&'static str>)>,
    /// The type of its props in that file, and each one's name there with the
    /// name the page has for it.
    pub(crate) props: Option<(&'static str, Vec<(&'static str, &'static str)>)>,
    /// The module of each entity's type, by the entity's name.
    pub(crate) types: BTreeMap<String, String>,
}

/// Where a page's file comes from, which its first lines say.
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

/// The React file of the page `name`, composed as `page` says.
///
/// # Errors
///
/// One line for each thing the spec names that is not there, or leaves out
/// that must be.
pub(crate) fn page(
    name: &str,
    page: &Composed<'_>,
    library: &Library,
    scope: &Scope,
    stamp: &Stamp<'_>,
) -> Result<String, Vec<String>> {
    let mut writer = Writer {
        library,
        scope,
        given: page.given,
        imports: BTreeMap::new(),
        used: BTreeSet::new(),
        faults: Vec::new(),
    };
    let wanted = page.layout.unwrap_or(APP);
    let Some((module, takes, regions)) = library.layouts.get(wanted) else {
        return Err(vec![format!(
            "there is no layout `{wanted}`; `ignibyte make:layout {wanted} …` makes one"
        )]);
    };
    writer.regions(page, wanted, takes, regions);
    let mut attributes = vec![writer.attribute("the layout", "title", page.title)];
    attributes.extend(writer.frame(page.frame, wanted, takes, regions));
    for region in regions.iter().filter(|region| *region != MAIN) {
        if let Some(blocks) = page.regions.get(region).filter(|all| !all.is_empty()) {
            let blocks = writer.blocks(&format!("region `{region}`"), blocks);
            attributes.push(Attribute::Region(region.clone(), blocks));
        }
    }
    let main = page
        .regions
        .get(MAIN)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let children = writer.blocks(&format!("region `{MAIN}`"), main);
    let given = writer.given();
    if !writer.faults.is_empty() {
        return Err(writer.faults);
    }
    let layout = format!("{wanted}Layout");
    let mut out = format!(
        "// @generated by `{}` (recipe `{}`) from `{}`.\n\
         // Never edit this file: change the spec, and `ignibyte regenerate` rewrites it.\n\
         // The spec is {}.\n\n",
        stamp.command, stamp.recipe, stamp.spec, stamp.hash
    );
    let (types, parameters) = writer.signature(name, &given);
    out.push_str(&writer.imported(&layout, module, types));
    out.push_str(&given);
    out.push_str(&parameters);
    let root = Element {
        name: layout,
        attributes,
        children: Children::Blocks(children),
    };
    out.push_str("    return (\n");
    root.print(2, &mut out);
    out.push_str("    );\n}\n");
    Ok(out)
}

/// An element, ready to be laid out.
#[derive(Debug)]
struct Element {
    /// Its name.
    name: String,
    /// Its attributes, in order.
    attributes: Vec<Attribute>,
    /// What stands in it.
    children: Children,
}

/// One attribute.
#[derive(Debug)]
enum Attribute {
    /// One on one line, as written.
    Plain(String),
    /// A region's, with the elements that fill it.
    Region(String, Vec<Element>),
}

/// What stands in an element.
#[derive(Debug)]
enum Children {
    /// Text, each word as written.
    Text(Vec<String>),
    /// Elements; none for one that is closed at once.
    Blocks(Vec<Element>),
}

/// The spaces `depth` levels in.
fn indent(depth: usize) -> String {
    "    ".repeat(depth)
}

/// Whether `text`, `depth` levels in, is within the formatter's width.
fn fits(depth: usize, text: &str) -> bool {
    depth * 4 + text.chars().count() <= rules::TS_WIDTH
}

impl Element {
    /// The element on one line; none when the formatter always breaks it.
    fn line(&self) -> Option<String> {
        let out = self.opening()?;
        match &self.children {
            Children::Blocks(blocks) if blocks.is_empty() => Some(format!("{out} />")),
            Children::Blocks(_) => None,
            Children::Text(words) => {
                let values = words.iter().filter(|word| word.contains('{')).count();
                (self.attributes.len() < 2 && values < 2)
                    .then(|| format!("{out}>{}</{}>", words.join(" "), self.name))
            }
        }
    }

    /// The opening tag on one line, without its end; none when an attribute
    /// is broken.
    fn opening(&self) -> Option<String> {
        let mut out = format!("<{}", self.name);
        for attribute in &self.attributes {
            match attribute {
                Attribute::Plain(text) => out.push_str(&format!(" {text}")),
                Attribute::Region(name, blocks) => match blocks.as_slice() {
                    [one] => out.push_str(&format!(" {name}={{{}}}", one.line()?)),
                    _ => return None,
                },
            }
        }
        Some(out)
    }

    /// Adds the element to `out`, `depth` levels in.
    fn print(&self, depth: usize, out: &mut String) {
        let at = indent(depth);
        if let Some(line) = self.line().filter(|line| fits(depth, line)) {
            out.push_str(&format!("{at}{line}\n"));
            return;
        }
        let empty = matches!(&self.children, Children::Blocks(blocks) if blocks.is_empty());
        let end = if empty { " />" } else { ">" };
        let opening = self
            .opening()
            .map(|opening| format!("{opening}{end}"))
            .filter(|opening| fits(depth, opening));
        if let Some(opening) = opening {
            out.push_str(&format!("{at}{opening}\n"));
        } else {
            out.push_str(&format!("{at}<{}\n", self.name));
            for attribute in &self.attributes {
                attribute.print(depth + 1, out);
            }
            out.push_str(&format!("{at}{}\n", end.trim_start()));
        }
        if empty {
            return;
        }
        match &self.children {
            Children::Blocks(blocks) => {
                for block in blocks {
                    block.print(depth + 1, out);
                }
            }
            Children::Text(words) => filled(words, depth + 1, out),
        }
        out.push_str(&format!("{at}</{}>\n", self.name));
    }
}

impl Attribute {
    /// Adds the attribute to `out` on lines of its own, `depth` levels in.
    fn print(&self, depth: usize, out: &mut String) {
        let at = indent(depth);
        match self {
            Self::Plain(text) => out.push_str(&format!("{at}{text}\n")),
            Self::Region(name, blocks) => {
                if let [one] = blocks.as_slice()
                    && let Some(line) = one.line()
                    && fits(depth, &format!("{name}={{{line}}}"))
                {
                    out.push_str(&format!("{at}{name}={{{line}}}\n"));
                    return;
                }
                out.push_str(&format!("{at}{name}={{\n"));
                match blocks.as_slice() {
                    [one] => one.print(depth + 1, out),
                    many => {
                        out.push_str(&format!("{}<>\n", indent(depth + 1)));
                        for one in many {
                            one.print(depth + 2, out);
                        }
                        out.push_str(&format!("{}</>\n", indent(depth + 1)));
                    }
                }
                out.push_str(&format!("{at}}}\n"));
            }
        }
    }
}

/// Adds `words` to `out` on as few lines as they fit, `depth` levels in. A
/// space beside a value is written out where the line ends at it.
fn filled(words: &[String], depth: usize, out: &mut String) {
    /// A space JSX keeps at the end of a line.
    const SPACE: &str = "{' '}";
    let mut line = String::new();
    for word in words {
        if line.is_empty() {
            line.clone_from(word);
        } else if fits(depth, &format!("{line} {word}")) {
            line.push(' ');
            line.push_str(word);
        } else {
            let space = if line.ends_with('}') || word.starts_with('{') {
                SPACE
            } else {
                ""
            };
            out.push_str(&format!("{}{line}{space}\n", indent(depth)));
            line.clone_from(word);
        }
    }
    out.push_str(&format!("{}{line}\n", indent(depth)));
}

/// The writing of one page.
struct Writer<'page> {
    /// The library.
    library: &'page Library,
    /// What its recipe gives it.
    scope: &'page Scope,
    /// What its handler does, when it is a plain page.
    given: &'page Table,
    /// The names it imports, by module.
    imports: BTreeMap<String, BTreeSet<String>>,
    /// The names of its props it uses, as it calls them.
    used: BTreeSet<String>,
    /// What of the spec is refused so far.
    faults: Vec<String>,
}

impl Writer<'_> {
    /// Refuses a region the layout `named` does not let a page fill, a
    /// required one left empty, and a `main` without the template's component.
    fn regions(&mut self, page: &Composed<'_>, named: &str, takes: &Takes, regions: &[String]) {
        let fillable = |region: &str| region == MAIN || takes.props.contains_key(region);
        let can: Vec<&str> = regions
            .iter()
            .map(String::as_str)
            .filter(|region| fillable(region))
            .collect();
        for region in page.regions.keys() {
            if !can.contains(&region.as_str()) {
                self.faults.push(format!(
                    "region `{region}`: the layout `{named}` has no such region for a page to \
                     fill; it has `{}`",
                    can.join("`, `")
                ));
            }
        }
        for region in can {
            let filled = page.regions.get(region).is_some_and(|all| !all.is_empty());
            let required = region == MAIN || takes.props.get(region) == Some(&true);
            if required && !filled {
                self.faults.push(format!(
                    "region `{region}`: the layout `{named}` requires it, and it is empty"
                ));
            }
        }
        if let Some(wanted) = page.template.holds() {
            let main = page
                .regions
                .get(MAIN)
                .map(Vec::as_slice)
                .unwrap_or_default();
            if !main.is_empty() && !main.iter().any(|block| block.has(wanted)) {
                self.faults.push(format!(
                    "region `{MAIN}`: the template `{}` holds a `{wanted}`, and it has none; a \
                     page of any components is `plain`",
                    page.template.name()
                ));
            }
        }
    }

    /// The layout's props beside its title and its regions.
    fn frame(
        &mut self,
        frame: &Table,
        named: &str,
        takes: &Takes,
        regions: &[String],
    ) -> Vec<Attribute> {
        let mut out = Vec::new();
        for (name, value) in frame {
            let own = ["title", "children"].contains(&name.as_str()) || regions.contains(name);
            if own || !takes.props.contains_key(name) {
                self.faults.push(format!(
                    "`frame.{name}`: the layout `{named}` takes no such prop from `[frame]`"
                ));
            } else {
                out.push(self.attribute("the layout", name, value));
            }
        }
        out
    }

    /// `blocks`, which stand at `place`.
    fn blocks(&mut self, place: &str, blocks: &[Block]) -> Vec<Element> {
        blocks
            .iter()
            .enumerate()
            .map(|(nth, block)| {
                let place = format!("{place}, component {} `{}`", nth + 1, block.component);
                self.block(&place, block)
            })
            .collect()
    }

    /// `block`, which is at `place`.
    fn block(&mut self, place: &str, block: &Block) -> Element {
        let held = block.text.is_some() || !block.holds.is_empty();
        match self.library.components.get(&block.component) {
            Some((module, takes)) => {
                self.imports
                    .entry(module.clone())
                    .or_default()
                    .insert(block.component.clone());
                self.judged(place, block, takes, held);
            }
            None => self.faults.push(format!(
                "{place}: the app has no such component; `ignibyte find` says what it has, and \
                 `ignibyte make:component {} --about …` begins one",
                block.component
            )),
        }
        if block.text.is_some() && !block.holds.is_empty() {
            self.faults.push(format!(
                "{place}: it has both `text` and `holds`; give it one"
            ));
        }
        let attributes = block
            .props
            .iter()
            .map(|(name, value)| self.attribute(place, name, value))
            .collect();
        let children = match &block.text {
            Some(text) => Children::Text(self.words(place, text)),
            None => Children::Blocks(self.blocks(place, &block.holds)),
        };
        Element {
            name: block.component.clone(),
            attributes,
            children,
        }
    }

    /// Refuses each prop of `block` that a component which `takes` these does
    /// not, and each it requires that is left out. `held` is whether something
    /// stands in it.
    fn judged(&mut self, place: &str, block: &Block, takes: &Takes, held: bool) {
        for name in block.props.keys() {
            if STYLED.contains(&name.as_str()) {
                self.faults.push(format!(
                    "{place}: `{name}` is the library's to give; a page has none"
                ));
            } else if name == "children" {
                self.faults.push(format!(
                    "{place}: what stands in it is `text` or `holds`, and no prop"
                ));
            } else if !takes.open && !takes.props.contains_key(name) {
                let known: Vec<&str> = takes
                    .props
                    .keys()
                    .map(String::as_str)
                    .filter(|name| *name != "children")
                    .collect();
                self.faults.push(format!(
                    "{place}: it takes no prop `{name}`; it takes `{}`",
                    known.join("`, `")
                ));
            }
        }
        if held && !takes.open && !takes.props.contains_key("children") {
            self.faults
                .push(format!("{place}: nothing can stand in it"));
        }
        for (name, value) in &block.props {
            let named = value.as_str().filter(|text| !text.contains('{'));
            let refused = named.and_then(icons::refused);
            if let Some(refused) = refused.filter(|_| takes.icons.contains(name)) {
                self.faults.push(format!("{place}: `{name}`: {refused}"));
            }
        }
        for (name, required) in &takes.props {
            let given = block.props.contains_key(name) || (name == "children" && held);
            if *required && !given {
                let what = if name == "children" {
                    "`text` or `holds`".to_owned()
                } else {
                    format!("the prop `{name}`")
                };
                self.faults.push(format!("{place}: it requires {what}"));
            }
        }
    }

    /// The attribute `name` with `value`, of what is at `place`.
    fn attribute(&mut self, place: &str, name: &str, value: &Value) -> Attribute {
        Attribute::Plain(match value {
            Value::Boolean(true) => name.to_owned(),
            Value::Boolean(false) => format!("{name}={{false}}"),
            Value::Integer(number) => format!("{name}={{{number}}}"),
            Value::Float(number) => format!("{name}={{{number}}}"),
            Value::String(text) => {
                let pieces = self.pieces(place, text);
                if pieces.iter().all(|piece| matches!(piece, Piece::Text(_))) {
                    format!("{name}={}", quoted(text))
                } else {
                    let inner: String = pieces
                        .iter()
                        .map(|piece| match piece {
                            Piece::Text(text) => text.replace('\\', "\\\\").replace('`', "\\`"),
                            Piece::Value(value) => format!("${{{value}}}"),
                        })
                        .collect();
                    format!("{name}={{`{inner}`}}")
                }
            }
            Value::Table(table) => match (table.len(), table.get("from")) {
                (1, Some(Value::String(from))) => {
                    format!("{name}={{{}}}", self.value(place, from))
                }
                _ => self.unread(place, name),
            },
            Value::Array(_) | Value::Datetime(_) => self.unread(place, name),
        })
    }

    /// Refuses the prop `name`, whose value is none a spec can say.
    fn unread(&mut self, place: &str, name: &str) -> String {
        self.faults.push(format!(
            "{place}: the prop `{name}` is a string, a number, `true`, `false` or \
             `{{ from = \"…\" }}`; a component that needs more has it in its own file"
        ));
        String::new()
    }

    /// The words of `text`, each with its values in braces.
    fn words(&mut self, place: &str, text: &str) -> Vec<String> {
        if text.contains(['<', '>']) {
            self.faults.push(format!(
                "{place}: `text` holds `<` or `>`; markup is a component's"
            ));
        }
        let whole: String = self
            .pieces(place, text)
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => text.clone(),
                Piece::Value(value) => format!("{{{value}}}"),
            })
            .collect();
        let words: Vec<String> = whole.split_whitespace().map(str::to_owned).collect();
        if words.is_empty() {
            self.faults.push(format!("{place}: its `text` is empty"));
        }
        words
    }

    /// `text` in pieces: itself, and the value each name in braces stands for.
    fn pieces(&mut self, place: &str, text: &str) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            let Some((name, then)) = after.split_once('}') else {
                break;
            };
            if !before.is_empty() {
                out.push(Piece::Text(before.to_owned()));
            }
            out.push(Piece::Value(self.value(place, name)));
            rest = then;
        }
        if rest.contains(['{', '}']) {
            self.faults.push(format!(
                "{place}: `{text}` has a brace with no partner; `{{name}}` is a value the page \
                 is given"
            ));
        }
        if !rest.is_empty() {
            out.push(Piece::Text(rest.to_owned()));
        }
        out
    }

    /// The value `from` names, which the page is then given. It is a name,
    /// and the names in it with `.` between, or `?.` after one that may be
    /// null.
    fn value(&mut self, place: &str, from: &str) -> String {
        let steps: Vec<&str> = from.split('.').collect();
        let last = steps.len().saturating_sub(1);
        let plain = steps.iter().enumerate().all(|(nth, step)| {
            let step = if nth < last {
                step.strip_suffix('?').unwrap_or(step)
            } else {
                step
            };
            step.starts_with(|c: char| c.is_ascii_alphabetic())
                && step.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        let first = steps
            .first()
            .map(|step| step.trim_end_matches('?'))
            .unwrap_or_default();
        let props = self
            .scope
            .props
            .iter()
            .flat_map(|(_, names)| names)
            .map(|(_, name)| *name);
        let given: Vec<String> = props
            .map(str::to_owned)
            .chain(self.given.keys().cloned())
            .collect();
        let half = self.scope.half.as_ref();
        if plain && given.iter().any(|name| name == first) {
            self.used.insert(first.to_owned());
        } else if let Some((module, _)) = half.filter(|(_, names)| plain && names.contains(&first))
        {
            self.imports
                .entry(module.clone())
                .or_default()
                .insert(first.to_owned());
        } else {
            let mut known = given;
            known.extend(
                half.iter()
                    .flat_map(|(_, names)| names)
                    .map(|name| (*name).to_owned()),
            );
            let known = if known.is_empty() {
                "it is given nothing; name what its handler gives in `[given]`".to_owned()
            } else {
                format!("it has `{}`", known.join("`, `"))
            };
            self.faults.push(format!(
                "{place}: `{from}` is nothing the page is given; {known}"
            ));
        }
        from.to_owned()
    }

    /// The `Props` of a plain page, as its file declares them; empty when its
    /// handler gives it nothing it uses.
    fn given(&mut self) -> String {
        let given = self.given;
        let mut out = String::new();
        for (name, value) in given {
            let ty = self.of(name, value);
            if self.used.contains(name) {
                out.push_str(&format!("    {name}: {ty};\n"));
            }
        }
        if out.is_empty() {
            out
        } else {
            format!("interface Props {{\n{out}}}\n\n")
        }
    }

    /// The TypeScript of the type `value`, which `[given]` has for `name`.
    fn of(&mut self, name: &str, value: &Value) -> String {
        match value {
            Value::String(text) => {
                let (whole, null) = match text.strip_suffix('?') {
                    Some(rest) => (rest, " | null"),
                    None => (text.as_str(), ""),
                };
                let (one, many) = match whole.strip_suffix("[]") {
                    Some(rest) => (rest, "[]"),
                    None => (whole, ""),
                };
                if let Some(module) = self.scope.types.get(one) {
                    let root = name.split('.').next().unwrap_or_default();
                    if self.used.contains(root) {
                        self.imports
                            .entry(module.clone())
                            .or_default()
                            .insert(one.to_owned());
                    }
                } else if !["string", "number", "boolean"].contains(&one) {
                    self.faults.push(format!(
                        "`given.{name}`: `{text}` is no type; it is `string`, `number`, \
                         `boolean` or an entity, then `[]` for many and `?` for one that may be \
                         null"
                    ));
                }
                format!("{one}{many}{null}")
            }
            Value::Table(table) => {
                let held: Vec<String> = table
                    .iter()
                    .map(|(inner, value)| {
                        format!("{inner}: {}", self.of(&format!("{name}.{inner}"), value))
                    })
                    .collect();
                format!("{{ {} }}", held.join("; "))
            }
            _ => {
                self.faults.push(format!(
                    "`given.{name}`: a type is a string, or a table of them"
                ));
                String::new()
            }
        }
    }

    /// The type the page imports for its props, when its recipe's file has
    /// it, and the line or lines that open its function. `own` is the page's
    /// own `Props`.
    fn signature(&self, name: &str, own: &str) -> (Option<&'static str>, String) {
        let mut names = Vec::new();
        let mut ty = None;
        if let Some((named, props)) = &self.scope.props {
            for (theirs, ours) in props {
                if self.used.contains(*ours) {
                    names.push(if theirs == ours {
                        (*theirs).to_owned()
                    } else {
                        format!("{theirs}: {ours}")
                    });
                    ty = Some(*named);
                }
            }
        }
        names.extend(
            self.given
                .keys()
                .filter(|name| self.used.contains(*name))
                .cloned(),
        );
        let open = format!("export default function {name}(");
        if names.is_empty() {
            return (None, format!("{open}) {{\n"));
        }
        let of = if own.is_empty() {
            ty.unwrap_or("Props")
        } else {
            "Props"
        };
        let line = format!("{open}{{ {} }}: {of}) {{", names.join(", "));
        if fits(0, &line) {
            return (ty, format!("{line}\n"));
        }
        let names: String = names.iter().map(|name| format!("    {name},\n")).collect();
        (ty, format!("{open}{{\n{names}}}: {of}) {{\n"))
    }

    /// The page's imports: Inertia's, then the app's by module. `layout` is
    /// the default of `module`, and `props` the type its recipe's file has.
    fn imported(&self, layout: &str, module: &str, props: Option<&'static str>) -> String {
        let mut lines: Vec<(String, String)> = Vec::new();
        let mut first = String::new();
        for (from, names) in &self.imports {
            let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
            names.sort_by_key(|name| name.to_lowercase());
            let kind = if from.starts_with("@/types/") {
                "import type"
            } else {
                "import"
            };
            let line = format!("{kind} {{ {} }} from '{from}';", names.join(", "));
            let line = if fits(0, &line) {
                line
            } else {
                let names: String = names.iter().map(|name| format!("    {name},\n")).collect();
                format!("{kind} {{\n{names}}} from '{from}';")
            };
            if from == INERTIA {
                first = format!("{line}\n\n");
            } else {
                lines.push((from.clone(), line));
            }
        }
        if let (Some(props), Some((half, _))) = (props, &self.scope.half) {
            lines.push((
                half.clone(),
                format!("import type {{ {props} }} from '{half}';"),
            ));
        }
        lines.push((
            module.to_owned(),
            format!("import {layout} from '{module}';"),
        ));
        // Stable, so a file's type stays under what else is of it.
        lines.sort_by(|(left, _), (right, _)| left.cmp(right));
        let lines: String = lines.iter().map(|(_, line)| format!("{line}\n")).collect();
        format!("{first}{lines}\n")
    }
}

/// A piece of a string.
enum Piece {
    /// Text.
    Text(String),
    /// A value, as code.
    Value(String),
}

impl Block {
    /// Whether it is the component `name`, or holds one.
    fn has(&self, name: &str) -> bool {
        self.component == name || self.holds.iter().any(|block| block.has(name))
    }

    /// The names of it and of what it holds, in order.
    pub(crate) fn names<'block>(&'block self, out: &mut Vec<&'block str>) {
        out.push(&self.component);
        for block in &self.holds {
            block.names(out);
        }
    }
}

/// `text` as an attribute's value, in the quotes the formatter gives it. An
/// entity in it, as `&amp;`, is one to JSX as well.
fn quoted(text: &str) -> String {
    if text.matches('"').count() > text.matches('\'').count() {
        format!("'{}'", text.replace('\'', "&apos;"))
    } else {
        format!("\"{}\"", text.replace('"', "&quot;"))
    }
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
    /// What a plain page is given.
    #[serde(default)]
    given: Table,
    /// The components of each region.
    regions: Regions,
}

/// What a page written by hand is to the command that composes one there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ByHand {
    /// The app's work, which is never written over.
    Kept,
    /// A page of Laravel's starter, which `make:shell` writes its own in
    /// place of.
    Starter,
}

/// A page to write: its component, and its recipe's command and output.
#[derive(Debug)]
pub(crate) struct Target<'page> {
    /// The component's name.
    pub(crate) name: &'page str,
    /// The command that makes it, as its first line says.
    pub(crate) command: &'page str,
    /// Its recipe.
    pub(crate) recipe: &'page str,
    /// Its path in the app.
    pub(crate) path: String,
    /// The route that shows it, as `/vehicles/{id}`; none for the page an error
    /// is drawn on.
    pub(crate) route: Option<&'page str>,
    /// What one written by hand there is.
    pub(crate) by_hand: ByHand,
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
    scope: &Scope,
) -> Result<Planned, Error> {
    let text = engine::read(&root.join(&spec.path))?.unwrap_or_else(|| spec.text.clone());
    let fixed: Fixed = toml::from_str(&text)
        .map_err(|error| Error::Specs(vec![format!("{}: {}", spec.path, error.message())]))?;
    let composed = Composed {
        template: fixed.template,
        layout: fixed.layout.as_deref(),
        title: &fixed.title,
        frame: &fixed.frame,
        given: &fixed.given,
        regions: &fixed.regions,
    };
    file(root, &spec.path, &text, &composed, target, library, scope)
}

/// The React file of `target`, composed as the spec at `spec`, whose text is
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
    scope: &Scope,
) -> Result<Planned, Error> {
    if target.by_hand == ByHand::Kept
        && engine::read(&root.join(&target.path))?.is_some_and(|text| !text.contains(MARK))
    {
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
    let text = page(target.name, composed, library, scope, &stamp).map_err(refused)?;
    Ok(Planned {
        path: target.path,
        kind: Kind::Generated,
        recipe: target.recipe.to_owned(),
        text,
        region: None,
        anchor: None,
    })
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
    /// What the page whose React file is `page` is made of, as the spec its
    /// first line names says; none for a page no spec composed.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when the spec is not read, and [`Error::Io`].
    pub(crate) fn of(root: &Path, page: &str) -> Result<Option<Self>, Error> {
        let first = page.lines().next().unwrap_or_default();
        let Some(spec) = first
            .split_once(" from `")
            .and_then(|(_, rest)| rest.strip_suffix("`."))
        else {
            return Ok(None);
        };
        let text = engine::read(&root.join(spec))?.unwrap_or_default();
        toml::from_str(&text)
            .map(Some)
            .map_err(|error| Error::Specs(vec![format!("{spec}: {}", error.message())]))
    }

    /// Each region with the components in it, each component once, in order:
    /// `main: Card, CardHeader`.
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

    /// Adds the block to `out` as an item of the array of tables `at`.
    fn write(&self, at: &str, out: &mut String) {
        out.push_str(&format!(
            "\n[[{at}]]\ncomponent = {}\n",
            entity::quote(&self.component)
        ));
        if !self.props.is_empty() {
            out.push_str(&format!("props = {}\n", inline(&self.props)));
        }
        if let Some(text) = &self.text {
            out.push_str(&format!("text = {}\n", entity::quote(text)));
        }
        for block in &self.holds {
            block.write(&format!("{at}.holds"), out);
        }
    }
}

/// The value the page is given as `name`.
pub(crate) fn from(name: &str) -> Value {
    Value::Table(Table::from_iter([(
        "from".to_owned(),
        Value::String(name.to_owned()),
    )]))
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

/// `value` as TOML on one line.
pub(crate) fn toml(value: &Value) -> String {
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
