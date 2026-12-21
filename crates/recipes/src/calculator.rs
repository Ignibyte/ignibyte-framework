//! The `calculator` recipe: a form of numbers whose outputs a formula works out,
//! in the browser as an input changes and on the server for a page with no
//! script, the two saying the same.

mod formula;

use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::catalog::Kind as Output;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::outputs;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::surface::Item;
use formula::Kind;
use formula::Language;
use formula::Node;

/// The folder of the specs.
const FOLDER: &str = "calculators";

/// The ending of a spec's file.
const SUFFIX: &str = ".calculator.toml";

/// The kinds a number may be.
const KINDS: [&str; 3] = ["money", "number", "percent"];

/// The names that are files of the module, which no calculator may have.
const KEPT: [&str; 1] = ["Mod"];

/// The names a calculator's Rust uses for itself.
const TAKEN: [&str; 4] = ["given", "defaults", "says", "self"];

/// One number the form asks for.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    /// Its name, in snake case.
    name: String,
    /// What its field says; the name in words when left out.
    label: Option<String>,
    /// `money`, `number` or `percent`.
    kind: String,
    /// Its value when the form is opened, or the query has none it can read.
    #[serde(default)]
    default: f64,
}

/// One number the form works out.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Worked {
    /// Its name, in snake case.
    name: String,
    /// What it is called beside its number; the name in words when left out.
    label: Option<String>,
    /// `money`, `number` or `percent`.
    kind: String,
    /// How it is worked out from the inputs and the outputs before it.
    formula: String,
}

/// A sentence shown while its condition holds.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Says {
    /// The condition: a comparison of the inputs and the outputs.
    when: String,
    /// What it says.
    text: String,
}

/// A calculator's spec, `calculators/<file>.calculator.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Calculator {
    /// The calculator, in Pascal case.
    name: String,
    /// One line saying what it works out.
    about: String,
    /// What the form asks for, in order.
    #[serde(default)]
    inputs: Vec<Input>,
    /// What it works out, in order.
    #[serde(default)]
    outputs: Vec<Worked>,
    /// What it says while a condition holds.
    #[serde(default)]
    says: Vec<Says>,
}

/// What `ignibyte make:calculator` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The calculator, in Pascal case.
    pub(crate) name: &'given str,
    /// One line saying what it works out.
    pub(crate) about: &'given str,
    /// Each input, `<name>:<kind>[=<default>]`.
    pub(crate) inputs: Vec<String>,
    /// Each output, `<name>:<kind> = <formula>`.
    pub(crate) outputs: Vec<String>,
    /// Each sentence, `<condition> => <text>`.
    pub(crate) says: Vec<String>,
}

/// An input, as the templates are given it.
#[derive(Debug, Serialize)]
struct InputView {
    /// Its name.
    name: String,
    /// What its field says.
    label: String,
    /// Its kind.
    kind: String,
    /// Its default, as Rust writes it.
    default: String,
    /// Whether a formula or a sentence reads it.
    read: bool,
    /// The signal the field is bound to, as an attribute's key.
    typed: String,
    /// That signal, as an expression reads it.
    typed_signal: String,
    /// The signal of its value, the default when the field is empty.
    key: String,
}

/// An output, as the templates are given it.
#[derive(Debug, Serialize)]
struct OutputView {
    /// Its name.
    name: String,
    /// What it is called.
    label: String,
    /// Its kind.
    kind: String,
    /// Its formula in Rust.
    rust: String,
    /// Its formula in the browser.
    browser: String,
    /// Its signal, as an attribute's key.
    key: String,
    /// Its signal, as an expression reads it.
    signal: String,
    /// The signal of its whole cents, as an attribute's key; none but for money.
    cents: Option<String>,
    /// The signal of the digits of its whole dollars, as an attribute's key;
    /// none but for money. A signal of its own, so that the text that groups
    /// them is within the engine's steps.
    dollars: Option<String>,
    /// Its text, as the browser writes it: what `src/calculators/mod.rs` writes.
    text: String,
}

/// A sentence, as the templates are given it.
#[derive(Debug, Serialize)]
struct SaysView {
    /// What it says.
    text: String,
    /// Its condition in Rust.
    rust: String,
    /// Its condition in the browser.
    browser: String,
}

/// A calculator, as the templates are given it.
#[derive(Debug, Serialize)]
struct View {
    /// Its spec's path.
    spec: String,
    /// Its name.
    name: String,
    /// What it works out.
    about: String,
    /// Its name in snake case: its module and its macro.
    file: String,
    /// Its name in kebab case: its component's file.
    kebab: String,
    /// Its inputs.
    inputs: Vec<InputView>,
    /// Its outputs.
    outputs: Vec<OutputView>,
    /// Its sentences.
    says: Vec<SaysView>,
}

/// What the module's template is given.
#[derive(Debug, Serialize)]
struct Listing<'views> {
    /// Every calculator.
    calculators: &'views [View],
}

impl Record for Calculator {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("calculator", &self.name, &self.about);
        if KEPT.contains(&self.name.as_str()) || rules::is_keyword(&rules::snake(&self.name)) {
            out.push(format!(
                "`{}` names a file that is not the calculator's",
                self.name
            ));
        }
        if self.inputs.is_empty() || self.outputs.is_empty() {
            out.push("a calculator has an input and an output at least".to_owned());
        }
        let mut known: Vec<&str> = Vec::new();
        let names = self
            .inputs
            .iter()
            .map(|one| (one.name.as_str(), one.kind.as_str()))
            .chain(
                self.outputs
                    .iter()
                    .map(|one| (one.name.as_str(), one.kind.as_str())),
            );
        for (name, kind) in names {
            out.extend(misnamed(name, &known));
            if !KINDS.contains(&kind) {
                out.push(format!(
                    "`{name}` is `{kind}`, and a number here is {}",
                    KINDS.join(", ")
                ));
            }
            known.push(name);
        }
        for (at, output) in self.outputs.iter().enumerate() {
            let before: Vec<&str> = self
                .inputs
                .iter()
                .map(|one| one.name.as_str())
                .chain(self.outputs.iter().take(at).map(|one| one.name.as_str()))
                .collect();
            if let Err(why) = read(&output.formula, &before, Kind::Number) {
                out.push(format!("the formula of `{}`: {why}", output.name));
            }
        }
        let all: Vec<&str> = known.clone();
        for says in &self.says {
            if let Err(why) = read(&says.when, &all, Kind::Flag) {
                out.push(format!("`{}` => …: {why}", says.when));
            }
            if says.text.trim().is_empty() {
                out.push(format!("`{}` says nothing", says.when));
            }
        }
        out
    }
}

/// Why `name` cannot be one of a calculator's numbers, beside `known`.
fn misnamed(name: &str, known: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    if !rules::is_snake(name) {
        out.push(format!("`{name}` is no name in snake case"));
    } else if formula::WORDS.contains(&name) || TAKEN.contains(&name) || rules::is_keyword(name) {
        out.push(format!("`{name}` is a word the formula or its Rust keeps"));
    }
    if known.contains(&name) {
        out.push(format!("`{name}` is named twice"));
    }
    out
}

/// `text` read as a formula of the names `known`, which is `wanted`.
fn read(text: &str, known: &[&str], wanted: Kind) -> Result<Node, String> {
    let node = Node::read(text)?;
    for name in node.names() {
        if !known.contains(&name.as_str()) {
            return Err(format!(
                "`{name}` is no input, nor an output before it; it may read {}",
                known.join(", ")
            ));
        }
    }
    match (node.kind()?, wanted) {
        (Kind::Number, Kind::Flag) => {
            Err("it is a number, where a comparison is wanted".to_owned())
        }
        (Kind::Flag, Kind::Number) => {
            Err("it is a comparison, where a number is wanted".to_owned())
        }
        _ => Ok(node),
    }
}

/// `words` in kebab case.
fn kebab(words: &str) -> String {
    words.replace('_', "-")
}

/// The signal Tessera names `key` by: each word after a `-` begins in capitals.
fn camel(key: &str) -> String {
    let pascal = rules::pascal(&key.replace('-', "_"));
    let mut chars = pascal.chars();
    chars
        .next()
        .map(|first| first.to_ascii_lowercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

impl Calculator {
    /// Its name in snake case.
    fn file(&self) -> String {
        rules::snake(&self.name)
    }

    /// Its spec, as the app keeps it.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.about)
        );
        for input in &self.inputs {
            out.push_str(&format!(
                "\n[[inputs]]\nname = {}\nkind = {}\ndefault = {:?}\n",
                entity::quote(&input.name),
                entity::quote(&input.kind),
                input.default
            ));
        }
        for output in &self.outputs {
            out.push_str(&format!(
                "\n[[outputs]]\nname = {}\nkind = {}\nformula = {}\n",
                entity::quote(&output.name),
                entity::quote(&output.kind),
                entity::quote(&output.formula)
            ));
        }
        for says in &self.says {
            out.push_str(&format!(
                "\n[[says]]\nwhen = {}\ntext = {}\n",
                entity::quote(&says.when),
                entity::quote(&says.text)
            ));
        }
        out
    }

    /// It as the templates are given it, from the spec at `spec`; none when a
    /// formula does not read, which [`Record::problems`] says.
    fn view(&self, spec: &str) -> Option<View> {
        let file = self.file();
        let prefix = kebab(&file);
        let key = |name: &str| format!("{prefix}-{}", kebab(name));
        let signal = |name: &str| format!("${}", camel(&key(name)));
        let names: Vec<&str> = self
            .inputs
            .iter()
            .map(|one| one.name.as_str())
            .chain(self.outputs.iter().map(|one| one.name.as_str()))
            .collect();
        let rust = |name: &str| name.to_owned();
        let browser = |name: &str| signal(name);
        let mut outputs = Vec::new();
        let mut read_names: Vec<String> = Vec::new();
        for output in &self.outputs {
            let node = read(&output.formula, &names, Kind::Number).ok()?;
            read_names.extend(node.names());
            outputs.push(OutputView {
                name: output.name.clone(),
                label: output
                    .label
                    .clone()
                    .unwrap_or_else(|| rules::sentence(&output.name)),
                kind: output.kind.clone(),
                rust: node.written(Language::Rust, &rust),
                browser: node.written(Language::Browser, &browser),
                key: key(&output.name),
                signal: signal(&output.name),
                cents: (output.kind == "money").then(|| format!("{}-cents", key(&output.name))),
                dollars: (output.kind == "money").then(|| format!("{}-dollars", key(&output.name))),
                text: shown(&output.kind, &signal(&output.name)),
            });
        }
        let mut says = Vec::new();
        for one in &self.says {
            let node = read(&one.when, &names, Kind::Flag).ok()?;
            read_names.extend(node.names());
            says.push(SaysView {
                text: one.text.clone(),
                rust: node.written(Language::Rust, &rust),
                browser: node.written(Language::Browser, &browser),
            });
        }
        let inputs = self
            .inputs
            .iter()
            .map(|input| InputView {
                name: input.name.clone(),
                label: input
                    .label
                    .clone()
                    .unwrap_or_else(|| rules::sentence(&input.name)),
                kind: input.kind.clone(),
                default: format!("{:?}", input.default),
                read: read_names.contains(&input.name),
                typed: format!("{}-typed", key(&input.name)),
                typed_signal: format!("{}Typed", signal(&input.name)),
                key: key(&input.name),
            })
            .collect();
        Some(View {
            spec: spec.to_owned(),
            name: self.name.clone(),
            about: self.about.clone(),
            kebab: prefix,
            file,
            inputs,
            outputs,
            says,
        })
    }
}

/// The browser's text of the signal `signal`, a number of the kind `kind`: the
/// same as `money`, `number` and `percent` of the module write.
fn shown(kind: &str, signal: &str) -> String {
    let number =
        format!("'' + (Math.sign({signal}) * Math.round(Math.abs({signal}) * 100) / 100 + 0)");
    match kind {
        "money" => {
            let cents = format!("{signal}Cents");
            let dollars = grouped(&format!("{signal}Dollars"));
            format!(
                "({signal} < 0 && {cents} > 0 ? '-' : '') + '$' + {dollars} + '.' + \
                 ({cents} % 100 < 10 ? '0' : '') + {cents} % 100"
            )
        }
        "percent" => format!("{number} + '%'"),
        _ => number,
    }
}

/// How many groups of three digits below the highest the dollars are parted
/// into; the module's `grouped` parts as many.
const GROUPS: i32 = 4;

/// The browser's text of `digits`, the text of a whole number, with a `,`
/// between its thousands: each group of three is a `slice` from the end, and
/// what is above the [`GROUPS`] is one group. The engine has no `Intl`, and an
/// expression is at most 2,048 characters.
fn grouped(digits: &str) -> String {
    let mut parts = Vec::new();
    for group in (1..=GROUPS).rev() {
        let end = -3 * group;
        let slice = if group == GROUPS {
            format!("{digits}.slice(0, {end})")
        } else {
            format!("{digits}.slice({}, {end})", end - 3)
        };
        parts.push(format!("({slice} ? {slice} + ',' : '')"));
    }
    parts.push(format!("{digits}.slice(-3)"));
    format!("({})", parts.join(" + "))
}

/// `text`, `<name>:<kind>[=<default>]`, as an input.
fn input(text: &str) -> Result<Input, String> {
    let (named, default) = match text.split_once('=') {
        Some((named, default)) => {
            let value: f64 = default
                .trim()
                .parse()
                .map_err(|_| format!("`--input {text}`: `{default}` is no number"))?;
            (named, value)
        }
        None => (text, 0.0),
    };
    let Some((name, kind)) = named.split_once(':') else {
        return Err(format!(
            "`--input {text}` is not `<name>:<kind>[=<default>]`"
        ));
    };
    Ok(Input {
        name: name.trim().to_owned(),
        label: None,
        kind: kind.trim().to_owned(),
        default,
    })
}

/// `text`, `<name>:<kind> = <formula>`, as an output.
fn output(text: &str) -> Result<Worked, String> {
    let Some((named, formula)) = text.split_once('=') else {
        return Err(format!(
            "`--output {text}` is not `<name>:<kind> = <formula>`"
        ));
    };
    let Some((name, kind)) = named.split_once(':') else {
        return Err(format!(
            "`--output {text}` is not `<name>:<kind> = <formula>`"
        ));
    };
    Ok(Worked {
        name: name.trim().to_owned(),
        label: None,
        kind: kind.trim().to_owned(),
        formula: formula.trim().to_owned(),
    })
}

/// `text`, `<condition> => <text>`, as a sentence.
fn says(text: &str) -> Result<Says, String> {
    let Some((when, said)) = text.split_once("=>") else {
        return Err(format!("`--says {text}` is not `<condition> => <text>`"));
    };
    Ok(Says {
        when: when.trim().to_owned(),
        text: said.trim().to_owned(),
    })
}

/// Every calculator's spec, with its path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn all(root: &Path) -> Result<Vec<(String, Calculator)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// `ignibyte make:calculator`: the calculator `given` describes.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused; [`Error::Drift`] when the app is behind
/// its specs already; and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: &Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let mut problems = Vec::new();
    let mut parsed = |found: Result<(), String>| {
        if let Err(why) = found {
            problems.push(why);
        }
    };
    let mut calculator = Calculator {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        inputs: Vec::new(),
        outputs: Vec::new(),
        says: Vec::new(),
    };
    for text in &given.inputs {
        parsed(input(text).map(|one| calculator.inputs.push(one)));
    }
    for text in &given.outputs {
        parsed(output(text).map(|one| calculator.outputs.push(one)));
    }
    for text in &given.says {
        parsed(says(text).map(|one| calculator.says.push(one)));
    }
    problems.extend(calculator.problems());
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let recipe = catalog::recipe("calculator")?;
    let path = render::path(
        &recipe,
        &recipe.output("spec")?.path,
        &[("file", &calculator.file())],
    )?;
    entity::regenerate(root, Drops::Refused, None, Mode::Check)?;
    let mut calculators = all(root)?;
    let new = [(path, calculator)];
    let seams: Vec<Planned> = plan(&new)?
        .into_iter()
        .filter(|one| one.kind == Output::Seam)
        .collect();
    record::absent(root, &format!("make:calculator {}", given.name), &seams)?;
    calculators.extend(new);
    calculators.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut out = engine::apply(root, &plan(&calculators)?, mode)?;
    if mode == Mode::Write {
        out.extend(entity::regenerate(root, Drops::Refused, None, mode)?);
    }
    Ok(out)
}

/// What `regenerate` writes for the app's calculators: nothing in an app that
/// never had one.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let calculators = all(root)?;
    let planned = plan(&calculators)?;
    let mut had = !calculators.is_empty();
    for one in &planned {
        had = had || engine::holds(root, one)?;
    }
    if had { Ok(planned) } else { Ok(Vec::new()) }
}

/// The app's calculators as the surface names them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, calculator)| {
            let item = Item {
                name: calculator.name,
                about: Some(calculator.about),
                path,
                ..Item::default()
            };
            ("calculator", item)
        })
        .collect())
}

/// Everything the recipe writes for `calculators`.
fn plan(calculators: &[(String, Calculator)]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("calculator")?;
    let mut views = Vec::new();
    let mut problems = Vec::new();
    for (path, calculator) in calculators {
        let found = calculator.problems();
        match calculator.view(path).filter(|_| found.is_empty()) {
            Some(view) => views.push(view),
            None => problems.extend(found.into_iter().map(|line| format!("{path}: {line}"))),
        }
    }
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let mut out = Vec::new();
    for output in &recipe.outputs {
        match output.kind {
            Output::Seam => out.extend(calculators.iter().map(|(path, calculator)| Planned {
                path: path.clone(),
                kind: output.kind,
                recipe: recipe.id.clone(),
                text: calculator.text(),
                region: None,
                anchor: None,
            })),
            Output::Wire => out.push(outputs::planned(&recipe, output)?),
            Output::Generated | Output::Region | Output::Once => {
                if output.path.contains("{{") {
                    for view in &views {
                        let names = [("file", view.file.as_str()), ("kebab", view.kebab.as_str())];
                        out.push(outputs::rendered(&recipe, output, &names, view)?);
                    }
                } else {
                    let listing = Listing {
                        calculators: &views,
                    };
                    out.push(outputs::rendered(&recipe, output, &[], &listing)?);
                }
            }
        }
    }
    Ok(out)
}
