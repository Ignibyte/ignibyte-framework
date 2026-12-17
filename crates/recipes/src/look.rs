//! The app's look: `look.toml`, and who its files belong to.
//!
//! The shell's recipe marks the files a look is made of: the library's
//! components, the layout and the stylesheet. On the base look they are
//! generated, with the colors, the radius and the font `look.toml` sets. In an
//! app with its own look they are seams. How a page is
//! drawn, the icons and the app's pages are generated in both.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::catalog;
use crate::catalog::Kind;
use crate::catalog::Recipe;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::error::Error;
use crate::outputs;
use crate::shell;

/// The look's spec, in the app.
pub(crate) const SPEC: &str = "look.toml";

/// The shell's outputs that are the spec, the stylesheet and the logo.
const OUTPUTS: (&str, &str, &str) = ("look", "theme", "ui-logo");

/// The shell's output that draws a page in its mode.
const SCRIPT: &str = "view-look";

/// The line of it that says the mode before a visitor picks one.
const FIRST: &str = "        const first = 'system';";

/// The shell's outputs that are a whole document.
const DOCUMENTS: [&str; 2] = ["view-document", "view-expired"];

/// What opens one.
const OPENS: &str = "<html lang=\"en\"";

/// The line of the stylesheet that opens what a dark page has instead.
const DARK: &str = "    name: 'dark';";

/// What the name of a color's variable begins with, which `look.toml` leaves out.
const COLOR: &str = "color-";

/// What the name of each variable of a corner begins with.
const RADIUS: &str = "radius-";

/// The line of the logo's component that says the app's name for a logo.
const LOGO: &str = "<span class=\"font-semibold tracking-tight\">{{ app_name }}</span>";

/// The folder a path of the app's own files starts in.
const PUBLIC: &str = "public";

/// The template of the spec of an app with its own look.
const OWN: &str = "look-own.toml";

/// What a file of Ignibyte's holds, and an app's never does.
const MARK: &str = "@generated";

/// Whose the look is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Whose {
    /// Ignibyte's, which an app sets and never edits.
    Base,
    /// The app's.
    Own,
}

impl Whose {
    /// The look `--look` names; the base when it was left out.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] for a word that is neither.
    pub(crate) fn parse(given: Option<&str>) -> Result<Self, Error> {
        match given {
            None | Some("base") => Ok(Self::Base),
            Some("own") => Ok(Self::Own),
            Some(other) => Err(Error::Refused(format!(
                "`--look {other}` is no look: `base` is Ignibyte's, which you set in `{SPEC}`, \
                 and `own` is the app's to write"
            ))),
        }
    }
}

/// How a page is drawn until its visitor picks.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Theme {
    /// As the visitor's system is.
    #[default]
    System,
    /// Dark.
    Dark,
    /// Light.
    Light,
}

impl Theme {
    /// Its name, in `look.toml` and in the browser.
    const fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// The page's script `text`, with this as the first mode.
    fn begun(self, text: &str) -> String {
        text.replacen(FIRST, &FIRST.replace("system", self.name()), 1)
    }

    /// The document `text`, drawn in this mode where no script runs. The system's
    /// is the stylesheet's own.
    fn stands(self, text: &str) -> String {
        match self {
            Self::System => text.to_owned(),
            Self::Dark | Self::Light => {
                text.replacen(OPENS, &format!("{OPENS} data-theme=\"{}\"", self.name()), 1)
            }
        }
    }
}

/// `look.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Look {
    /// Whose it is.
    #[serde(rename = "look")]
    whose: Whose,
    /// How a page is drawn until its visitor picks, in either look.
    #[serde(default)]
    theme: Theme,
    /// How round a corner is.
    radius: Option<String>,
    /// The font's family, and those to use in its place.
    font: Option<String>,
    /// The colors that are not the base's, by their names in the stylesheet.
    #[serde(default)]
    colors: BTreeMap<String, String>,
    /// Those of a dark page.
    #[serde(default)]
    dark: BTreeMap<String, String>,
    /// The logo; the app's name stands for one it has not.
    #[serde(default)]
    logo: Logo,
}

/// The logo, by the address of each file: `/logo.svg` is `public/logo.svg`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Logo {
    /// The one on a light page, and on a dark one that has none of its own.
    light: Option<String>,
    /// The one on a dark page.
    dark: Option<String>,
}

impl Logo {
    /// What is refused of it in the app at `root`, one line each.
    fn problems(&self, root: &Path) -> Vec<String> {
        let mut out = Vec::new();
        for (key, given) in [("light", &self.light), ("dark", &self.dark)] {
            let Some(address) = given else { continue };
            if !is_picture(address) {
                out.push(format!(
                    "`logo.{key}` is `{address}`, and a logo is a file of `{PUBLIC}/` by its \
                     address, as `/logo.svg`: an `svg`, `png`, `webp` or `avif`, its name of \
                     letters, digits, `-`, `_` and `.`"
                ));
            } else if !root.join(format!("{PUBLIC}{address}")).is_file() {
                out.push(format!(
                    "`logo.{key}` is `{address}`, and there is no `{PUBLIC}{address}`"
                ));
            }
        }
        if self.light.is_none() && self.dark.is_some() {
            out.push(
                "`logo.dark` is set and `logo.light` is not; a light page needs one".to_owned(),
            );
        }
        out
    }

    /// Whether nothing of it is set.
    const fn is_unset(&self) -> bool {
        self.light.is_none() && self.dark.is_none()
    }

    /// The logo's component `text`, drawing these files.
    fn drawn(&self, text: &str) -> String {
        let Some(light) = &self.light else {
            return text.to_owned();
        };
        let image = |file: &str, mode: &str| {
            format!("<img src=\"{file}\" alt=\"{{{{ app_name }}}}\" class=\"{mode}h-8 w-auto\">")
        };
        let drawn = match &self.dark {
            Some(dark) => format!(
                "{}\n{}",
                image(light, "dark:hidden "),
                image(dark, "hidden dark:block ")
            ),
            None => image(light, ""),
        };
        text.replacen(LOGO, &drawn, 1)
    }
}

impl Look {
    /// The look of an app that sets nothing.
    pub(crate) fn plain(whose: Whose) -> Self {
        Self {
            whose,
            theme: Theme::default(),
            radius: None,
            font: None,
            colors: BTreeMap::new(),
            dark: BTreeMap::new(),
            logo: Logo::default(),
        }
    }

    /// The look of the app at `root`; none when it has no `look.toml`.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] naming each key that is refused, and [`Error::Io`]
    /// when the file cannot be read.
    fn read(root: &Path, recipe: &Recipe) -> Result<Option<Self>, Error> {
        let Some(text) = engine::read(&root.join(SPEC))? else {
            return Ok(None);
        };
        let look: Self = toml::from_str(&text)
            .map_err(|error| Error::Specs(vec![format!("{SPEC}: {}", error.message())]))?;
        let mut problems = look.problems(stylesheet(recipe)?);
        problems.extend(look.logo.problems(root));
        if problems.is_empty() {
            Ok(Some(look))
        } else {
            Err(Error::Specs(
                problems
                    .into_iter()
                    .map(|line| format!("{SPEC}: {line}"))
                    .collect(),
            ))
        }
    }

    /// What in the spec is refused, given the base's stylesheet, one line
    /// each.
    fn problems(&self, stylesheet: &str) -> Vec<String> {
        let mut out = Vec::new();
        let sets = self.radius.is_some()
            || self.font.is_some()
            || !self.colors.is_empty()
            || !self.dark.is_empty()
            || !self.logo.is_unset();
        if self.whose == Whose::Own && sets {
            out.push(
                "`look = \"own\"` sets no `radius`, `font`, `colors`, `dark` or `logo`: the files \
                 are the app's, so set them in `resources/css/ignibyte.css` and \
                 `resources/views/components/ui/logo.html`"
                    .to_owned(),
            );
        }
        if let Some(radius) = self.radius.as_deref().filter(|text| !is_length(text)) {
            out.push(format!(
                "`radius` is `{radius}`, and a radius is a number with `rem`, `em` or `px`, \
                 as `0.5rem` or `0px`"
            ));
        }
        if let Some(font) = self.font.as_deref().filter(|text| !is_family(text)) {
            out.push(format!(
                "`font` is `{font}`, and a font is families joined by `, `, each of letters, \
                 digits, spaces and `-`, in `'…'` when it has a space"
            ));
        }
        let known: Vec<&str> = colors(stylesheet).collect();
        for (table, set) in [("colors", &self.colors), ("dark", &self.dark)] {
            for (name, value) in set {
                if !known.contains(&name.as_str()) {
                    out.push(format!(
                        "`{table}.{name}` is no color of the look; they are {}",
                        known.join(", ")
                    ));
                }
                if !is_color(value) {
                    out.push(format!(
                        "`{table}.{name}` is `{value}`, and a color is `#rrggbb` or one of \
                         `oklch(…)`, `oklab(…)`, `hsl(…)` and `rgb(…)`"
                    ));
                }
            }
        }
        out
    }

    /// The base's stylesheet `text` with what the look sets.
    fn dress(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut colors = &self.colors;
        for line in text.lines() {
            if line == DARK {
                colors = &self.dark;
            }
            let set = variable(line).and_then(|name| {
                let value = match name.strip_prefix(COLOR) {
                    Some(color) => colors.get(color),
                    None => self.radius.as_ref().filter(|_| name.starts_with(RADIUS)),
                };
                value.map(|value| (name, value))
            });
            match set {
                Some((name, value)) => out.push_str(&format!("    --{name}: {value};")),
                None => out.push_str(line),
            }
            out.push('\n');
        }
        if let Some(font) = &self.font {
            out.push_str(&format!(
                "\n@layer base {{\n    html {{\n        font-family: {font};\n    }}\n}}\n"
            ));
        }
        out
    }

    /// `planned`, an output of the shell's, as the look has it.
    ///
    /// # Errors
    ///
    /// [`Error::Recipe`] when the recipe has no spec for an own look.
    pub(crate) fn settle(
        &self,
        recipe: &Recipe,
        id: &str,
        planned: Planned,
    ) -> Result<Planned, Error> {
        let text = match (self.whose, id) {
            (_, SCRIPT) => self.theme.begun(&planned.text),
            (_, _) if DOCUMENTS.contains(&id) => self.theme.stands(&planned.text),
            (Whose::Own, _) if id == OUTPUTS.0 => {
                let text = recipe.template(OWN).ok_or_else(|| {
                    Error::Recipe(format!("recipes/shell/templates/{OWN}: it does not exist"))
                })?;
                match self.theme {
                    Theme::System => text.to_owned(),
                    theme => format!("{text}theme = \"{}\"\n", theme.name()),
                }
            }
            (Whose::Base, _) if id == OUTPUTS.1 => self.dress(&planned.text),
            (Whose::Base, _) if id == OUTPUTS.2 => self.logo.drawn(&planned.text),
            (Whose::Own, _) if recipe.output(id)?.look => {
                return Ok(Planned {
                    kind: Kind::Seam,
                    text: unmarked(&planned.text),
                    ..planned
                });
            }
            _ => return Ok(planned),
        };
        Ok(Planned { text, ..planned })
    }
}

/// The look of the app at `root`, whose shell is there: the base's when it
/// has no `look.toml`. The files it is made of must be its owner's.
///
/// # Errors
///
/// [`Error::Specs`] for a `look.toml` that is refused; [`Error::Refused`]
/// naming each file of the look that is the app's while the look is the
/// base's, or Ignibyte's while it is the app's; and [`Error::Io`] for a file
/// that cannot be read.
pub(crate) fn current(root: &Path, recipe: &Recipe) -> Result<Look, Error> {
    let found = Look::read(root, recipe)?;
    let gone = found.is_none();
    let look = found.unwrap_or_else(|| Look::plain(Whose::Base));
    let mut other = Vec::new();
    for output in recipe.outputs.iter().filter(|output| output.look) {
        let text = engine::read(&root.join(&output.path))?;
        let is_base = look.whose == Whose::Base;
        if text.is_some_and(|text| text.contains(MARK) != is_base) {
            other.push(format!("`{}`", output.path));
        }
    }
    let files = match other.as_slice() {
        [] => return Ok(look),
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} and {} more of the look's files", rest.len()),
    };
    Err(Error::Refused(match look.whose {
        Whose::Base => format!(
            "{files}: the app's, since no line says `{MARK}`, and {} would write over it. Put \
             `look = \"own\"` in `{SPEC}` when the app has its own look; remove the file to have \
             Ignibyte's back",
            if gone {
                format!("with no `{SPEC}` the base look")
            } else {
                "the base look".to_owned()
            }
        ),
        Whose::Own => format!(
            "{files}: still Ignibyte's, while `{SPEC}` says the look is the app's. Put \
             `look = \"base\"` back, then run `ignibyte look own`, which hands the files over"
        ),
    }))
}

/// `ignibyte look own`: the look's files are the app's from here on, and
/// nothing a visitor sees has changed.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell, has its own look already, or
/// a file of the look is not as the recipe writes it; what [`current`] and
/// [`engine::apply`] return.
pub(crate) fn own(root: &Path, mode: Mode) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, so it has no look; run `ignibyte make:shell --look own`"
                .to_owned(),
        ));
    }
    let recipe = catalog::recipe("shell")?;
    let look = current(root, &recipe)?;
    if look.whose == Whose::Own {
        return Err(Error::Refused(format!(
            "`{SPEC}` says the look is the app's already"
        )));
    }
    let mut files = Vec::new();
    for output in recipe.outputs.iter().filter(|output| output.look) {
        files.push(look.settle(&recipe, &output.id, outputs::planned(&recipe, output)?)?);
    }
    if let Err(error) = engine::apply(root, &files, Mode::Check) {
        return Err(match error {
            Error::Drift(lines) => Error::Refused(format!(
                "the look is not as Ignibyte wrote it; run `ignibyte regenerate` first:\n  {}",
                lines.join("\n  ")
            )),
            error => error,
        });
    }
    // Written over, this once: the files are Ignibyte's until they are.
    let mut handed: Vec<Planned> = files
        .into_iter()
        .map(|planned| Planned {
            text: unmarked(&planned.text),
            ..planned
        })
        .collect();
    let spec = outputs::planned(&recipe, recipe.output(OUTPUTS.0)?)?;
    let own = Look {
        theme: look.theme,
        ..Look::plain(Whose::Own)
    };
    let spec = own.settle(&recipe, OUTPUTS.0, spec)?;
    handed.push(Planned {
        kind: Kind::Generated,
        ..spec
    });
    engine::apply(root, &handed, mode)
}

/// The base's stylesheet.
fn stylesheet(recipe: &Recipe) -> Result<&'static str, Error> {
    let output = recipe.output(OUTPUTS.1)?;
    output
        .template
        .as_deref()
        .and_then(|name| recipe.template(name))
        .ok_or_else(|| Error::Recipe("recipes/shell: the stylesheet has no template".to_owned()))
}

/// `text` without the header that says Ignibyte writes it, and the blank
/// line under it.
fn unmarked(text: &str) -> String {
    let Some((first, rest)) = text.split_once('\n') else {
        return text.to_owned();
    };
    if first.contains(MARK) {
        rest.strip_prefix('\n').unwrap_or(rest).to_owned()
    } else {
        text.to_owned()
    }
}

/// The name of the variable `line` of the stylesheet gives a value.
fn variable(line: &str) -> Option<&str> {
    let (name, _) = line.trim().strip_prefix("--")?.split_once(": ")?;
    Some(name)
}

/// The names of the look's colors, in the order of `stylesheet`.
fn colors(stylesheet: &str) -> impl Iterator<Item = &str> {
    stylesheet
        .lines()
        .take_while(|line| *line != DARK)
        .filter_map(variable)
        .filter_map(|name| name.strip_prefix(COLOR))
}

/// Whether `text` is the address of a picture among the app's own files.
fn is_picture(text: &str) -> bool {
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    let kind = text.rsplit_once('.').map(|(_, kind)| kind);
    matches!(kind, Some("svg" | "png" | "webp" | "avif"))
        && text
            .strip_prefix('/')
            .is_some_and(|path| path.split('/').all(plain))
}

/// Whether `text` is one CSS color, written out.
fn is_color(text: &str) -> bool {
    /// The functions that give a color from numbers.
    const FUNCTIONS: [&str; 4] = ["oklch(", "oklab(", "hsl(", "rgb("];
    if let Some(digits) = text.strip_prefix('#') {
        return [3, 4, 6, 8].contains(&digits.len())
            && digits.chars().all(|c| c.is_ascii_hexdigit());
    }
    FUNCTIONS
        .iter()
        .find_map(|function| text.strip_prefix(function))
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|numbers| {
            let mut numbers = numbers
                .split([' ', ',', '/'])
                .filter(|part| !part.is_empty());
            let sound = numbers.clone().all(|part| {
                let part = part.strip_suffix('%').unwrap_or(part);
                part.parse::<f64>().is_ok_and(f64::is_finite)
            });
            sound && numbers.nth(2).is_some()
        })
}

/// Whether `text` is a length a corner can have. The stylesheet counts with
/// it, and CSS takes no length from a `0` without a unit.
fn is_length(text: &str) -> bool {
    ["rem", "em", "px"]
        .iter()
        .find_map(|unit| text.strip_suffix(unit))
        .is_some_and(|number| {
            number.chars().all(|c| c.is_ascii_digit() || c == '.') && number.parse::<f64>().is_ok()
        })
}

/// Whether `text` is a list of font families.
fn is_family(text: &str) -> bool {
    let plain = |name: &str, spaces: bool| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || (spaces && c == ' '))
    };
    text.split(", ").all(|family| {
        family
            .strip_prefix('\'')
            .and_then(|rest| rest.strip_suffix('\''))
            .map_or_else(|| plain(family, false), |name| plain(name, true))
    })
}
