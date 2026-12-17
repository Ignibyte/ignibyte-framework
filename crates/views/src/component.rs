//! What a component or a layout says it may be given, in the comment its
//! template opens with.
//!
//! ```text
//! {#
//! A button, or with an `href` a link that looks like one.
//!
//! @prop text: text -- What it says.
//! @prop variant: default|ghost = default -- How it looks.
//! @slot -- What stands in it.
//! @icons check x
//! -#}
//! {% macro button(text, variant="default") -%}
//! ```
//!
//! A prop with no default must be given. The macro's own parameters say the same
//! ([`mistakes`]), since they are what the engine goes by.

use crate::code;
use crate::template;
use crate::template::Piece;
use crate::template::Shape;

/// What the first comment of a generated file says, which is no declaration.
const GENERATED: &str = "@generated";

/// What a prop may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Words, or a number shown as words.
    Text,
    /// The name of an icon.
    Icon,
    /// Whether something is so.
    Flag,
    /// A list.
    List,
    /// Anything the server gives.
    Data,
    /// One of these words, or of these numbers.
    OneOf(Vec<String>),
}

/// One thing a component may be given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prop {
    /// Its name.
    pub name: String,
    /// What it may be.
    pub kind: Kind,
    /// What it is when it is not given, as the template writes it; none when it
    /// must be given.
    pub default: Option<String>,
    /// What it is for.
    pub about: String,
}

/// What a component or a layout may be given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declaration {
    /// What it is.
    pub about: String,
    /// Its props, in order.
    pub props: Vec<Prop>,
    /// What stands in it is for; none when nothing may.
    pub slot: Option<String>,
    /// The icons it draws by itself.
    pub icons: Vec<String>,
}

impl Declaration {
    /// The prop called `name`.
    #[must_use]
    pub fn prop(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|prop| prop.name == name)
    }
}

/// What the template `source` says it may be given; none when it opens with no
/// such comment.
///
/// # Errors
///
/// The line that is not understood, with why.
pub fn declaration(source: &str) -> Result<Option<Declaration>, (usize, String)> {
    let Some(comment) = template::pieces(source)
        .into_iter()
        .take_while(|piece| piece.shape != Shape::Tag && piece.shape != Shape::Print)
        .find(|piece| piece.shape == Shape::Comment && !piece.text.contains(GENERATED))
    else {
        return Ok(None);
    };
    let mut out = Declaration::default();
    let mut about = Vec::new();
    for (count, line) in comment.text.lines().enumerate() {
        let line = line.trim().trim_end_matches('-').trim_end();
        let fault = |why: String| (comment.line + count, why);
        if let Some(rest) = line.strip_prefix("@prop ") {
            out.props.push(prop(rest).map_err(fault)?);
        } else if let Some(rest) = line.strip_prefix("@slot") {
            let about = rest.trim().strip_prefix("--").unwrap_or_default().trim();
            out.slot = Some(about.to_owned());
        } else if let Some(rest) = line.strip_prefix("@icons ") {
            out.icons = rest.split_whitespace().map(str::to_owned).collect();
        } else if line.starts_with('@') {
            return Err(fault(format!(
                "`{line}` is none of `@prop`, `@slot` and `@icons`"
            )));
        } else if out.props.is_empty() && !line.is_empty() {
            about.push(line);
        }
    }
    out.about = about.join(" ");
    Ok(Some(out))
}

/// The prop `line` declares.
fn prop(line: &str) -> Result<Prop, String> {
    let (what, about) = line
        .split_once(" -- ")
        .ok_or_else(|| format!("`{line}` does not say what it is for, after ` -- `"))?;
    let (name, rest) = what
        .split_once(':')
        .ok_or_else(|| format!("`{what}` has no `:` and type"))?;
    let (kind, default) = match rest.split_once(" = ") {
        Some((kind, default)) => (kind.trim(), Some(default.trim())),
        None => (rest.trim(), None),
    };
    let kind = match kind {
        "text" => Kind::Text,
        "icon" => Kind::Icon,
        "flag" => Kind::Flag,
        "list" => Kind::List,
        "data" => Kind::Data,
        words if words.contains('|') => Kind::OneOf(
            words
                .split('|')
                .map(|word| word.trim().to_owned())
                .collect(),
        ),
        other => {
            return Err(format!(
                "`{other}` is no type; they are `text`, `icon`, `flag`, `list`, `data`, and words \
                 joined by `|`"
            ));
        }
    };
    let default = match (&kind, default) {
        (Kind::OneOf(words), Some(default)) if !words.iter().any(|word| word == default) => {
            return Err(format!("`{default}` is none of `{}`", words.join("|")));
        }
        (Kind::OneOf(_), Some(default)) if !is_number(default) => Some(format!("\"{default}\"")),
        (_, default) => default.map(str::to_owned),
    };
    Ok(Prop {
        name: name.trim().to_owned(),
        kind,
        default,
        about: about.trim().to_owned(),
    })
}

/// Whether `word` is a whole number.
pub(crate) fn is_number(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| c.is_ascii_digit())
}

/// A component's macro.
struct Macro {
    /// Its name.
    name: String,
    /// Its parameters, each with its default as it is written.
    parameters: Vec<(String, Option<String>)>,
    /// Its line, from 1.
    line: usize,
}

/// The macro the template `source` has; none when it has none.
fn signature(source: &str) -> Option<Macro> {
    let Piece { text, line, .. } = template::pieces(source)
        .into_iter()
        .find(|piece| piece.shape == Shape::Tag && template::word(&piece.text) == "macro")?;
    let rest = text.split_once("macro")?.1.trim_start();
    let (name, _) = rest.split_once('(')?;
    let inside = code::group(rest.get(name.len()..)?)?;
    let parameters = code::arguments(inside)
        .into_iter()
        .map(|(parameter, value)| match parameter {
            Some(parameter) => (parameter, Some(value)),
            None => (value, None),
        })
        .collect();
    Some(Macro {
        name: name.trim().to_owned(),
        parameters,
        line,
    })
}

/// What is wrong with a component's template: `file` is its name without the
/// folder, as `page-header`. Each fault has its line.
#[must_use]
pub fn mistakes(file: &str, source: &str) -> Vec<(usize, String)> {
    let declared = match declaration(source) {
        Ok(Some(declared)) => declared,
        Ok(None) => {
            return vec![(
                1,
                "it opens with no comment that says what it is and what it may be given".to_owned(),
            )];
        }
        Err(fault) => return vec![fault],
    };
    let wanted = file.replace('-', "_");
    let Some(Macro {
        name,
        parameters,
        line,
    }) = signature(source)
    else {
        return vec![(1, format!("it has no macro `{wanted}`"))];
    };
    let mut out = Vec::new();
    if name != wanted {
        out.push((
            line,
            format!("its macro is `{name}`, and its file says `{wanted}`"),
        ));
    }
    let said: Vec<(String, Option<String>)> = declared
        .props
        .iter()
        .map(|prop| (prop.name.clone(), prop.default.clone()))
        .collect();
    if said != parameters {
        let shown: Vec<String> = said
            .iter()
            .map(|(name, default)| match default {
                Some(default) => format!("{name}={default}"),
                None => name.clone(),
            })
            .collect();
        out.push((
            line,
            format!(
                "its macro and its `@prop` lines differ; they say `{wanted}({})`",
                shown.join(", ")
            ),
        ));
    }
    if declared.slot.is_some() != source.contains("caller()") {
        out.push((
            line,
            "`@slot` and `caller()` go together: the one says what the other draws".to_owned(),
        ));
    }
    out
}
