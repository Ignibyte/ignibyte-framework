//! The detector's entry: the app's templates, held to its Rust.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_views::call;
use ignibyte_views::component;
use ignibyte_views::component::Declaration;
use ignibyte_views::template;
use ignibyte_views::template::Shape;
use minijinja::Environment;

use super::address;
use super::address::Address;
use super::address::Goes;
use super::address::Route;
use super::drawn;
use super::finding::Finding;
use super::finding::Rule;
use super::given;
use super::given::Given;
use super::names;
use super::names::Names;
use crate::error::Error;
use crate::files;

/// What a template's file name ends in.
const SUFFIX: &str = ".html";

/// What opens the name of one of Laravel's own templates.
const FRAMEWORK: &str = "laravel::";

/// The names every template has from Laravel: its functions, its globals and
/// the errors of a form, then `MiniJinja`'s own functions.
const LARAVEL: [&str; 24] = [
    "app_name",
    "app_url",
    "attributes",
    "csp_nonce",
    "csrf_field",
    "csrf_token",
    "error",
    "errors",
    "feature",
    "form_errors",
    "head",
    "mail_logo",
    "mail_text",
    "old",
    "route",
    "session",
    "url",
    "vendor_asset",
    "vite",
    "debug",
    "dict",
    "namespace",
    "range",
    "self",
];

/// A template of the app's.
#[derive(Debug)]
struct Template {
    /// Its file, relative to the root.
    path: PathBuf,
    /// The names it reads and does not set.
    reads: BTreeSet<String>,
    /// What it says of others.
    names: Names,
    /// Its text.
    source: String,
}

/// The app's templates by name.
type Templates = BTreeMap<String, Template>;

/// Judges every template of the app at `root`, and of its modules, and answers
/// the findings in path and line order. An empty answer is a pass.
///
/// # Errors
///
/// [`Error::Read`] when a file cannot be read, and [`Error::Parse`] when one of
/// the app's `.rs` files is not Rust.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    let all = given::all(root)?;
    let (templates, mut findings) = templates(root)?;
    findings.extend(all.loose.into_iter().map(|(path, line)| {
        Finding {
            path,
            line,
            rule: Rule::Loose,
            message:
                "`view` is called beside the pages; answer with `page`, whose struct is held to \
                  its template"
                    .to_owned(),
        }
    }));
    let mut named = Vec::new();
    for template in templates.values() {
        let others = template.names.shares.iter().chain(&template.names.imports);
        named.extend(
            others
                .filter(|(name, _)| is_absent(&templates, &findings, name))
                .map(|(name, line)| absent(&template.path, *line, name)),
        );
        for (name, _) in &template.names.imports {
            named.extend(macros(&templates, name));
        }
        named.extend(wrong_calls(&templates, template));
        named.extend(wrong_sets(&templates, template));
    }
    for given in &all.given {
        let taken = given.names.intersection(&all.shared);
        named.extend(taken.filter(|_| given.is_page).map(|name| Finding {
            path: given.path.clone(),
            line: given.line,
            rule: Rule::Taken,
            message: format!(
                "`{}` gives `{name}`, which every page is given; call it something else",
                given.by
            ),
        }));
        if is_absent(&templates, &findings, &given.view) {
            named.push(absent(&given.path, given.line, &given.view));
            continue;
        }
        let shared = given.is_page.then_some(&all.shared);
        named.extend(ungiven(&templates, given, shared));
    }
    named.extend(keyless(&templates));
    named.extend(unsaid(&templates));
    if let Some(routes) = address::routes(root)? {
        for template in templates.values() {
            named.extend(nowhere(template, &routes));
        }
    }
    findings.extend(named);
    findings.sort();
    findings.dedup();
    Ok(findings)
}

/// The app's templates and its modules', and a finding for each that does not
/// compile.
fn templates(root: &Path) -> Result<(Templates, Vec<Finding>), Error> {
    let mut folders = vec![(String::new(), root.join(files::VIEWS))];
    for module in files::modules(root)? {
        let folder = root.join("modules").join(&module).join(files::VIEWS);
        folders.push((format!("{module}::"), folder));
    }
    let (mut out, mut findings) = (Templates::new(), Vec::new());
    for (space, folder) in folders.iter().filter(|(_, folder)| folder.is_dir()) {
        for file in files::files(folder)? {
            let path = file.strip_prefix(root).unwrap_or(&file).to_path_buf();
            let inside = file.strip_prefix(folder).unwrap_or(&file).to_string_lossy();
            let Some(stem) = inside.strip_suffix(SUFFIX) else {
                continue;
            };
            let source = files::read(&file)?;
            match read(&source) {
                Ok(reads) => {
                    let name = format!("{space}{}", stem.replace('/', "."));
                    let names = names::names(&source);
                    let template = Template {
                        path,
                        reads,
                        names,
                        source,
                    };
                    out.insert(name, template);
                }
                Err(error) => findings.push(Finding {
                    path,
                    line: error.line().unwrap_or(1),
                    rule: Rule::Broken,
                    message: format!("it does not compile: {error}"),
                }),
            }
        }
    }
    Ok((out, findings))
}

/// The names the template `source` reads and does not set.
fn read(source: &str) -> Result<BTreeSet<String>, minijinja::Error> {
    let environment = Environment::new();
    let template = environment.template_from_str(source)?;
    Ok(template.undeclared_variables(false).into_iter().collect())
}

/// Whether the app has no template `name`, neither one that compiles nor one a
/// finding names. Laravel's own are not looked for.
fn is_absent(templates: &Templates, findings: &[Finding], name: &str) -> bool {
    let file = format!("{}{SUFFIX}", name.replace('.', "/"));
    !name.starts_with(FRAMEWORK)
        && !templates.contains_key(name)
        && !findings
            .iter()
            .any(|finding| finding.rule == Rule::Broken && finding.path.ends_with(&file))
}

/// The finding for the template `name`, which `path` names at `line`.
fn absent(path: &Path, line: usize, name: &str) -> Finding {
    Finding {
        path: path.to_path_buf(),
        line,
        rule: Rule::Absent,
        message: format!("it names the template `{name}`, and the app has none"),
    }
}

/// A finding for each name the component `name` reads that is no parameter of
/// its macro, and for each way it does not say what it may be given.
fn macros(templates: &Templates, name: &str) -> Vec<Finding> {
    let Some(template) = templates.get(name) else {
        return Vec::new();
    };
    let mut out = unknown(template, &BTreeSet::new(), &|read| {
        format!("a macro reads `{read}`, and has no such parameter")
    });
    let file = name.rsplit('.').next().unwrap_or(name);
    let mistakes = component::mistakes(file, &template.source);
    out.extend(mistakes.into_iter().map(|(line, message)| Finding {
        path: template.path.clone(),
        line,
        rule: Rule::Undeclared,
        message,
    }));
    out
}

/// What the template `name` says it may be given; none when it says nothing, or
/// not so that it is understood.
fn declared(templates: &Templates, name: &str) -> Option<Declaration> {
    component::declaration(&templates.get(name)?.source)
        .ok()
        .flatten()
}

/// A finding for each component `template` draws that is given what it does not
/// take.
fn wrong_calls(templates: &Templates, template: &Template) -> Vec<Finding> {
    let mut out = Vec::new();
    for call in call::calls(&template.source) {
        let Some(declared) = declared(templates, &call.template) else {
            continue;
        };
        let mistakes = call::mistakes(&call, &declared);
        out.extend(mistakes.into_iter().map(|message| Finding {
            path: template.path.clone(),
            line: call.line,
            rule: Rule::Prop,
            message,
        }));
    }
    out
}

/// A finding for each name `template` sets that its layout does not take, or not
/// so.
fn wrong_sets(templates: &Templates, template: &Template) -> Vec<Finding> {
    let layout = template
        .names
        .extends
        .as_deref()
        .and_then(|name| declared(templates, name));
    let Some(layout) = layout else {
        return Vec::new();
    };
    call::sets(&template.source)
        .into_iter()
        .filter_map(|(name, value, line)| {
            let message = match layout.prop(&name) {
                Some(prop) => call::refused(prop, &value)?,
                None => format!(
                    "`{name}` is set for the layout, which takes no such thing; what is the \
                     page's own is set in its block"
                ),
            };
            Some(Finding {
                path: template.path.clone(),
                line,
                rule: Rule::Prop,
                message,
            })
        })
        .collect()
}

/// A finding for each template that draws `given` and reads a name neither it
/// nor `shared` gives: its own, those it extends and those it includes.
fn ungiven(
    templates: &Templates,
    given: &Given,
    shared: Option<&BTreeSet<String>>,
) -> Vec<Finding> {
    let mut names = given.names.clone();
    names.extend(shared.into_iter().flatten().cloned());
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut left = vec![given.view.clone()];
    while let Some(name) = left.pop() {
        let Some(template) = templates.get(&name).filter(|_| seen.insert(name.clone())) else {
            continue;
        };
        // What a layout can do without is no page's to give.
        let optional = declared(templates, &name).map(|declared| declared.props);
        names.extend(
            optional
                .into_iter()
                .flatten()
                .filter(|prop| prop.default.is_some())
                .map(|prop| prop.name),
        );
        out.extend(unknown(template, &names, &|read| {
            format!(
                "it reads `{read}`, which `{}` of {} does not give",
                given.by,
                given.path.display()
            )
        }));
        names.extend(template.names.sets.iter().cloned());
        left.extend(template.names.shares.iter().map(|(name, _)| name.clone()));
    }
    out
}

/// A finding for each name `template` reads that neither `given` nor Laravel
/// gives, with what `says` says of it.
fn unknown(
    template: &Template,
    given: &BTreeSet<String>,
    says: &dyn Fn(&str) -> String,
) -> Vec<Finding> {
    template
        .reads
        .iter()
        .filter(|name| !given.contains(*name) && !LARAVEL.contains(&name.as_str()))
        .map(|name| Finding {
            path: template.path.clone(),
            line: line(&template.source, name),
            rule: Rule::Ungiven,
            message: says(name),
        })
        .collect()
}

/// The template a form of the library is drawn by, which an app of its own look
/// owns.
const FORM_VIEW: &str = "components.ui.form-view";

/// A finding when the app's form view has a form that does not call
/// `form_keys`, the generated macro that sends what the server gives a form to
/// send back (`once`, `version` and `seen`): without them an action is refused
/// and a stale edit cannot say what changed.
fn keyless(templates: &Templates) -> Option<Finding> {
    let template = templates.get(FORM_VIEW)?;
    if template.source.contains("form_keys(") {
        return None;
    }
    let (at, _) = template
        .source
        .lines()
        .enumerate()
        .find(|(_, text)| text.contains("<form"))?;
    Some(Finding {
        path: template.path.clone(),
        line: at + 1,
        rule: Rule::Keyless,
        message: "the form does not send its keys through `form_keys`, which keeps them as the \
                  server asks; put `{% from \"components.ui.form-keys\" import form_keys %}` at \
                  the top and `{{ form_keys(form) }}` inside the form, after its `csrf_field()`, \
                  in place of any hidden `once`, `version` or `seen` of its own"
            .to_owned(),
    })
}

/// The macro of [`FORM_VIEW`].
const FORM_MACRO: &str = "form_view";

/// What of a field says its value changed after the form was opened.
const CHANGED: &str = "is_changed";

/// A finding when nothing the app's form view draws reads [`CHANGED`], itself or in a
/// component it calls or a part it includes: a stale edit then says that the row
/// changed, and not what of it. An app's own look made before the library said so is
/// one, and its files are the app's.
fn unsaid(templates: &Templates) -> Option<Finding> {
    let template = templates.get(FORM_VIEW)?;
    let form = (FORM_VIEW.to_owned(), Some(FORM_MACRO.to_owned()));
    let source = |name: &str| templates.get(name).map(|one| one.source.as_str());
    if drawn::reads(form, CHANGED, source) {
        return None;
    }
    Some(Finding {
        path: template.path.clone(),
        line: line(&template.source, FORM_MACRO),
        rule: Rule::Unsaid,
        message: "a form whose row changed after it was opened does not say which fields did; \
                  where it says so, under `{% if form.is_stale %}`, put `{{ \
                  form.fields|selectattr(\"is_changed\")|map(attribute=\"label\")|join(\", \") }}`, or \
                  have `ui/field-input.html` say it of each field whose `field.is_changed` is set"
            .to_owned(),
    })
}

/// A finding for each address `template` sends a form or a cancel link to that
/// no one of `routes` answers.
fn nowhere(template: &Template, routes: &[Route]) -> Vec<Finding> {
    let mut sent: Vec<(usize, Option<Address>, Goes)> = Vec::new();
    for called in call::calls(&template.source) {
        for (name, value) in &called.given {
            let goes = match name.as_deref() {
                Some("action") => Goes::Write,
                Some("cancel") => Goes::Read,
                _ => continue,
            };
            sent.push((called.line, Address::of_expression(value), goes));
        }
    }
    for (line, action) in address::posted(&template.source) {
        sent.push((line, Address::of_attribute(&action), Goes::Write));
    }
    sent.into_iter()
        .filter_map(|(line, address, goes)| address.map(|address| (line, address, goes)))
        .filter(|(_, address, goes)| !address.is_routed(routes, *goes))
        .map(|(line, address, goes)| Finding {
            path: template.path.clone(),
            line,
            rule: Rule::Nowhere,
            message: match goes {
                Goes::Write => format!(
                    "a form posts to `{address}`, and no route of `surface.jsonl` takes a write \
                     there; change the address where it is written (a page's spec, for a \
                     composed page), or `ignibyte surface` when the route is new"
                ),
                Goes::Read => format!(
                    "a cancel link goes to `{address}`, and no route of `surface.jsonl` answers \
                     it; change the address where it is written (a page's spec, for a composed \
                     page)"
                ),
            },
        })
        .collect()
}

/// The line of the template `source` that first reads `name`.
fn line(source: &str, name: &str) -> usize {
    template::pieces(source)
        .iter()
        .filter(|piece| matches!(piece.shape, Shape::Print | Shape::Tag))
        .find(|piece| {
            piece
                .text
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| word == name)
        })
        .map_or(1, |piece| piece.line)
}
