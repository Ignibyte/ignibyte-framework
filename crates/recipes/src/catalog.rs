//! The recipes `ignibyte` carries: each `recipes/<id>/recipe.toml` with its
//! templates, embedded by `build.rs`, in the order `recipes/catalog.toml`
//! lists them.

use serde::{Deserialize, Serialize};

use crate::error::Error;

include!(concat!(env!("OUT_DIR"), "/recipes.rs"));

/// `recipes/catalog.toml`: the folders, in the order commands are listed.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Listing {
    /// The format of the recipe folders, `ignibyte-recipes/1`.
    schema: String,
    /// The recipe folders.
    folders: Vec<String>,
}

/// The format of the recipe folders this build reads.
const SCHEMA: &str = "ignibyte-recipes/1";

/// One recipe: a capability, the command that makes it, and what it writes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recipe {
    /// The recipe's name, which is its folder's: `entity`.
    pub(crate) id: String,
    /// `build` for a new capability, `extend` for a change to one.
    #[serde(rename = "goal")]
    pub(crate) _goal: String,
    /// What the recipe makes, for a reader choosing one.
    pub(crate) capability: String,
    /// The command line, as help shows it.
    pub(crate) command: String,
    /// One line of help.
    pub(crate) about: String,
    /// The folder of the recipe's golden output.
    #[serde(rename = "golden")]
    pub(crate) _golden: String,
    /// The pin that holds the golden, `<path>::<function>`.
    #[serde(rename = "pin")]
    pub(crate) _pin: String,
    /// The command's arguments.
    #[serde(default, rename = "argument")]
    pub(crate) arguments: Vec<Argument>,
    /// The files the recipe writes.
    #[serde(default, rename = "output")]
    pub(crate) outputs: Vec<Output>,
    /// The places a person or an agent may edit afterwards.
    #[serde(default, rename = "seam")]
    pub(crate) seams: Vec<toml::Table>,
    /// The npm packages the recipe's files import, which the app's
    /// `package.json` must list.
    #[serde(default)]
    pub(crate) packages: Vec<String>,
    /// The capabilities the recipe's `.rs` files may hold, as the
    /// hand-built detector names them.
    #[serde(default)]
    pub(crate) marks: Vec<String>,
    /// Those of `marks` the files carry beside what the command makes: the
    /// recipe is not the way to one of the app's own.
    #[serde(default)]
    pub(crate) beside: Vec<String>,
    /// Where the app recipe's starter is; the other recipes have none.
    pub(crate) starter: Option<Starter>,
    /// The files and folders of the starter an app does not keep.
    #[serde(default)]
    pub(crate) remove: Vec<String>,
    /// What the app recipe changes in the starter, in order.
    #[serde(default, rename = "edit")]
    pub(crate) edits: Vec<Edit>,
    /// The checks that hold the recipe's output.
    #[serde(default, rename = "detector")]
    pub(crate) _detectors: Vec<toml::Table>,
    /// The templates, by name.
    #[serde(skip)]
    pub(crate) templates: &'static [(&'static str, &'static str)],
}

/// Laravel's starter, at the pin.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Starter {
    /// Its repository.
    pub(crate) url: String,
    /// The hash it is fetched at.
    pub(crate) hash: String,
    /// The version of `laravel-rust` the recipes write for, as `0.7.0`.
    pub(crate) framework: String,
    /// The version of `laravel-vite-rust` that goes with it.
    pub(crate) vite: String,
}

/// One change to a file of the starter.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Edit {
    /// The file.
    pub(crate) path: String,
    /// The text it holds exactly once.
    pub(crate) from: String,
    /// What replaces it; `{{ name }}` is the app's name.
    pub(crate) to: String,
    /// What the change is for.
    pub(crate) note: String,
}

/// One argument of a recipe's command.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Argument {
    /// The argument's name: `field` is `--field`, or the positional `<field>`.
    pub(crate) id: String,
    /// One line of help.
    pub(crate) help: String,
    /// How it is given.
    #[serde(default)]
    pub(crate) form: Form,
    /// The value's name in help.
    pub(crate) value_name: Option<String>,
}

/// How an argument is given on the command line.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Form {
    /// By position, required.
    #[default]
    Positional,
    /// `--name value`, once.
    Option,
    /// `--name value`, any number of times.
    Many,
    /// `--name`, with no value.
    Flag,
}

/// One file a recipe writes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Output {
    /// The name the recipe's code knows the output by.
    pub(crate) id: String,
    /// The path in the app, with `<name>` placeholders.
    pub(crate) path: String,
    /// Who owns the file after it is written.
    pub(crate) kind: Kind,
    /// The template that renders it; none when the recipe's code does.
    pub(crate) template: Option<String>,
    /// A region's lines or a wire's line, when it is the same for every app.
    pub(crate) text: Option<String>,
    /// A region's name.
    pub(crate) region: Option<String>,
    /// A wire goes before the line holding this.
    pub(crate) before: Option<String>,
    /// A wire goes after the line holding this.
    pub(crate) after: Option<String>,
    /// Where the file was taken from, when it is somebody else's: it is written
    /// byte for byte, with no header of ours.
    pub(crate) vendored: Option<String>,
    /// Whether it is a part of the app's look, which an app may own.
    #[serde(default)]
    pub(crate) look: bool,
    /// What the file holds.
    pub(crate) note: String,
}

/// Who owns a file a recipe wrote.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The recipe's: `regenerate` rewrites it whenever it differs.
    Generated,
    /// Written once and never again: a migration.
    Once,
    /// Written once, then the app's to edit.
    Seam,
    /// The app's file, in which the recipe owns the lines between its two
    /// markers.
    Region,
    /// The app's file, which must hold one line of the recipe's. The recipe
    /// puts it beside an anchor line, and the app may move it.
    Wire,
}

impl Kind {
    /// The kind as a `recipe.toml` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Generated => "generated",
            Self::Once => "once",
            Self::Seam => "seam",
            Self::Region => "region",
            Self::Wire => "wire",
        }
    }
}

/// Every recipe, in the catalog's order.
///
/// # Errors
///
/// [`Error::Recipe`] when the catalog or a `recipe.toml` does not parse, or
/// a listed folder is not embedded.
pub(crate) fn recipes() -> Result<Vec<Recipe>, Error> {
    let listing: Listing = toml::from_str(CATALOG)
        .map_err(|error| Error::Recipe(format!("recipes/catalog.toml: {error}")))?;
    if listing.schema != SCHEMA {
        return Err(Error::Recipe(format!(
            "recipes/catalog.toml: schema `{}` is not `{SCHEMA}`",
            listing.schema
        )));
    }
    listing
        .folders
        .iter()
        .map(|folder| recipe(folder))
        .collect()
}

/// The recipe in the folder `id`.
///
/// # Errors
///
/// [`Error::Recipe`] when no such folder is embedded or its `recipe.toml`
/// does not parse.
pub(crate) fn recipe(id: &str) -> Result<Recipe, Error> {
    let (_, text, templates) = FOLDERS
        .iter()
        .find(|(folder, _, _)| *folder == id)
        .ok_or_else(|| Error::Recipe(format!("no recipe folder `{id}` is embedded")))?;
    let mut recipe: Recipe = toml::from_str(text)
        .map_err(|error| Error::Recipe(format!("recipes/{id}/recipe.toml: {error}")))?;
    recipe.templates = templates;
    Ok(recipe)
}

impl Recipe {
    /// The output the recipe's code knows as `id`.
    ///
    /// # Errors
    ///
    /// [`Error::Recipe`] when `recipe.toml` lists no such output.
    pub(crate) fn output(&self, id: &str) -> Result<&Output, Error> {
        self.outputs
            .iter()
            .find(|output| output.id == id)
            .ok_or_else(|| {
                Error::Recipe(format!(
                    "recipes/{}/recipe.toml lists no output `{id}`",
                    self.id
                ))
            })
    }

    /// Every type and component the recipe's templates import or declare by
    /// a name of their own. What a template is rendered for stands beside
    /// them, so it may have none of these names.
    pub(crate) fn names(&self) -> impl Iterator<Item = &'static str> {
        const OPENS: [&str; 5] = ["use ", "import ", "pub struct ", "pub enum ", "pub type "];
        self.templates
            .iter()
            .flat_map(|(_, text)| text.lines())
            .filter_map(|line| {
                let line = line.trim_start();
                OPENS.iter().find_map(|opens| line.strip_prefix(opens))
            })
            .flat_map(|line| line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
            .filter(|word| word.starts_with(|c: char| c.is_ascii_uppercase()))
    }

    /// The text of the template `name`.
    pub(crate) fn template(&self, name: &str) -> Option<&'static str> {
        self.templates
            .iter()
            .find(|(template, _)| *template == name)
            .map(|(_, text)| *text)
    }
}

/// The templates of the recipe `list` that others include: a list is written
/// in the same words wherever it is.
const PARTS: [&str; 2] = ["half.rs.tmpl", "index.rs.tmpl"];

/// Each part of a template that any recipe's may include, with its text.
///
/// # Errors
///
/// [`Error::Recipe`] when the recipe `list` is missing or lacks one.
pub(crate) fn parts() -> Result<Vec<(&'static str, &'static str)>, Error> {
    let list = recipe("list")?;
    PARTS
        .iter()
        .map(|name| {
            let text = list.template(name);
            text.map(|text| (*name, text))
                .ok_or_else(|| Error::Recipe(format!("recipes/list has no template `{name}`")))
        })
        .collect()
}

/// A recipe as the hand-built detector reads it: what its files may hold,
/// and the command that makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Maker {
    /// The recipe's id.
    pub recipe: String,
    /// The recipe's command, up to its first argument: `ignibyte make:crud`.
    pub command: String,
    /// The capabilities its `.rs` files may hold.
    pub marks: Vec<String>,
    /// The capabilities the command makes one of the app's own of.
    pub makes: Vec<String>,
}

/// Every recipe as a [`Maker`], in the catalog's order.
///
/// # Errors
///
/// [`Error::Recipe`] when the catalog or a `recipe.toml` does not parse.
pub fn makers() -> Result<Vec<Maker>, Error> {
    Ok(recipes()?
        .into_iter()
        .map(|recipe| Maker {
            command: recipe
                .command
                .split(' ')
                .take(2)
                .collect::<Vec<_>>()
                .join(" "),
            // A command that takes a name makes something of the app's own
            // each time; `make:shell` does not.
            makes: recipe
                .marks
                .iter()
                .filter(|mark| recipe.command.contains('<') && !recipe.beside.contains(mark))
                .cloned()
                .collect(),
            recipe: recipe.id,
            marks: recipe.marks,
        })
        .collect())
}

/// What is wrong with the embedded recipes, one line each; none when they
/// are sound. The catalog pin holds this empty.
///
/// It checks that the catalog lists exactly the embedded folders, that each
/// folder's id is its name, that each output's template exists, and that a
/// template's first line agrees with its kind: a `generated` or `once`
/// output starts with a line holding ``@generated by `ignibyte `` and
/// ``(recipe `<id>`)``, after the fields a skill opens with, and a `seam` holds
/// no `@generated`. A vendored file is not headed.
#[must_use]
pub fn problems() -> Vec<String> {
    let mut out = Vec::new();
    let listed = match toml::from_str::<Listing>(CATALOG) {
        Ok(listing) => listing.folders,
        Err(error) => return vec![format!("recipes/catalog.toml: {error}")],
    };
    for (folder, _, _) in FOLDERS {
        if !listed.iter().any(|id| id == folder) {
            out.push(format!(
                "recipes/catalog.toml does not list the folder `{folder}`"
            ));
        }
    }
    for id in &listed {
        match recipe(id) {
            Ok(recipe) if recipe.id != *id => {
                out.push(format!(
                    "recipes/{id}/recipe.toml: its id is `{}`",
                    recipe.id
                ));
            }
            Ok(recipe) => out.extend(template_problems(&recipe)),
            Err(error) => out.push(error.to_string()),
        }
    }
    out
}

/// What is wrong with `recipe`'s templates.
fn template_problems(recipe: &Recipe) -> Vec<String> {
    let mut out = Vec::new();
    let id = &recipe.id;
    for output in &recipe.outputs {
        let anchors = usize::from(output.before.is_some()) + usize::from(output.after.is_some());
        if output.kind == Kind::Wire && (output.text.is_none() || anchors != 1) {
            out.push(format!(
                "recipes/{id}/recipe.toml: the wire `{}` needs `text` and one of `before` and `after`",
                output.id
            ));
        }
        let Some(name) = &output.template else {
            continue;
        };
        let at = format!("recipes/{id}/templates/{name}");
        let Some(text) = recipe.template(name) else {
            out.push(format!(
                "{at}: the output `{}` names it, and it does not exist",
                output.id
            ));
            continue;
        };
        if output.vendored.is_some() {
            continue;
        }
        // A skill's client reads the fields it opens with, between two `---`.
        let body = text
            .strip_prefix("---\n")
            .and_then(|fields| fields.split_once("\n---\n"))
            .map_or(text, |(_, body)| body.trim_start());
        let first = body.lines().next().unwrap_or_default();
        let headed = first.contains("@generated by `ignibyte ")
            && first.contains(&format!("(recipe `{id}`)"));
        match output.kind {
            Kind::Generated | Kind::Once if !headed => out.push(format!(
                "{at}: the first line of a `{}` output must hold ``@generated by `ignibyte …` \
                 (recipe `{id}`)``",
                output.kind.name()
            )),
            Kind::Seam | Kind::Region | Kind::Wire if text.contains("@generated") => {
                out.push(format!(
                    "{at}: a `{}` output holds no `@generated`",
                    output.kind.name()
                ));
            }
            Kind::Generated | Kind::Once | Kind::Seam | Kind::Region | Kind::Wire => {}
        }
    }
    out
}
