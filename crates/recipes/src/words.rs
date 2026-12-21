//! A notification's words, declared in its spec: its fields, what code gives
//! it, and the lines of its mail and its notice, each naming fields as
//! `{field}`. From them the notification's Rust and its mail's view are
//! written, so code only builds it. A line that names an optional field is
//! left out when it has none, and a `lines` field alone on its line is a list.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::entity;
use crate::rules;

/// The types a field may have, and the Rust each is.
const TYPES: [(&str, &str); 3] = [
    ("text", "String"),
    ("number", "i64"),
    ("lines", "Vec<String>"),
];

/// The field every mail has: the name of whom it goes to.
const NAME: &str = "name";

/// What a mail says, under its subject and its greeting.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mail {
    /// Its lines, in order.
    #[serde(default)]
    says: Vec<String>,
}

/// The notice kept in the inbox.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Notice {
    /// Its title; the subject when none.
    title: Option<String>,
    /// Its lines under the title.
    #[serde(default)]
    says: Vec<String>,
    /// The path it leads to; the inbox when none.
    link: Option<String>,
}

/// A piece of a line: text, or a field it names.
#[derive(Debug, PartialEq, Eq)]
enum Piece {
    /// Text as it is.
    Text(String),
    /// `{field}`.
    Field(String),
}

/// A field as the spec declares it.
#[derive(Debug, Clone, Copy)]
struct Declared<'spec> {
    /// Its name.
    name: &'spec str,
    /// Its type: `text`, `number` or `lines`.
    kind: &'spec str,
    /// Whether it may have none.
    optional: bool,
}

/// What the templates of a declared notification are given.
#[derive(Debug, Serialize)]
pub(crate) struct Words {
    /// The subject, as a Rust literal.
    subject: String,
    /// The subject, as the view's markup.
    heading: String,
    /// Each field, with its Rust type and whether the mail is given it.
    fields: Vec<Shown>,
    /// The mail's lines, as the view's markup.
    mail: Vec<String>,
    /// The notice's title, as a Rust expression.
    title: String,
    /// What the notice says under its title, as a Rust expression of a text,
    /// or nothing.
    body: Option<String>,
    /// The path the notice leads to, as a Rust expression, or nothing.
    link: Option<String>,
}

/// The words `make:notification` writes for the fields it is given.
#[derive(Debug)]
pub(crate) struct Made {
    /// The fields, by name.
    pub(crate) fields: BTreeMap<String, String>,
    /// A line of the mail naming each, when it is mailed.
    pub(crate) mail: Option<Mail>,
    /// A line of the notice naming each, when it is kept.
    pub(crate) notice: Option<Notice>,
}

/// A field, as the templates write it.
#[derive(Debug, Serialize)]
struct Shown {
    /// Its name.
    name: String,
    /// Its Rust type.
    rust: String,
    /// Whether the mail is given it.
    mailed: bool,
    /// Whether it is copied, not cloned: a number.
    copied: bool,
}

/// The fields `fields` declares, in their names' order, with what is wrong
/// with each.
fn declared(fields: &BTreeMap<String, String>) -> (Vec<Declared<'_>>, Vec<String>) {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for (name, kind) in fields {
        let (bare, optional) = kind
            .strip_suffix('?')
            .map_or((kind.as_str(), false), |bare| (bare, true));
        if !rules::is_snake(name) || rules::is_keyword(name) || name == NAME {
            problems.push(format!(
                "`{name}` is not a field's name: snake case, not a word of Rust's, and not \
                 `{NAME}`, which the mail has"
            ));
        }
        if !TYPES.iter().any(|(one, _)| *one == bare) {
            problems.push(format!(
                "`{name} = \"{kind}\"` is no type: `text`, `number` or `lines`, the first two \
                 optional with `?`"
            ));
        } else if bare == "lines" && optional {
            problems.push(format!(
                "`{name} = \"lines?\"`: a list says none when it is empty, so it is not optional"
            ));
        }
        out.push(Declared {
            name,
            kind: bare,
            optional,
        });
    }
    (out, problems)
}

/// The pieces of `line`, or why it cannot be read.
fn pieces(line: &str) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find(['{', '}']) {
        let (before, from) = rest.split_at(open);
        if !before.is_empty() {
            out.push(Piece::Text(before.to_owned()));
        }
        let close = from.find('}').filter(|_| from.starts_with('{'));
        let Some(close) = close else {
            return Err(format!("`{line}` has a `{{` or a `}}` that names no field"));
        };
        let name = from.get(1..close).unwrap_or_default();
        out.push(Piece::Field(name.to_owned()));
        rest = from.get(close + 1..).unwrap_or_default();
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest.to_owned()));
    }
    Ok(out)
}

/// The field `name`, among `fields`.
fn field<'all, 'spec>(
    fields: &'all [Declared<'spec>],
    name: &str,
) -> Option<&'all Declared<'spec>> {
    fields.iter().find(|one| one.name == name)
}

/// What is wrong with `line`, a line of `what`: a field it names that is
/// not there, a list that is not alone, and, when `whole` (a title, a link),
/// a field that may have none.
fn line_problems(what: &str, line: &str, fields: &[Declared<'_>], whole: bool) -> Vec<String> {
    let pieces = match pieces(line) {
        Ok(pieces) => pieces,
        Err(problem) => return vec![format!("{what}: {problem}")],
    };
    let mut out = Vec::new();
    for piece in &pieces {
        let Piece::Field(name) = piece else { continue };
        match field(fields, name) {
            None => out.push(format!("{what}: `{{{name}}}` names no field of `[fields]`")),
            Some(one) if whole && (one.optional || one.kind == "lines") => out.push(format!(
                "{what}: `{{{name}}}` may have none, and {what} always says something"
            )),
            Some(one) if one.kind == "lines" && pieces.len() > 1 => {
                out.push(format!("{what}: `{{{name}}}` is a list, alone on its line"));
            }
            Some(_) => {}
        }
    }
    out
}

/// What is wrong with a notification's words: `subject`, `fields`, `mail`
/// and `notice` of its spec, sent by `mail` and kept by `app` as its `via`
/// says.
pub(crate) fn problems(
    subject: Option<&str>,
    fields: Option<&BTreeMap<String, String>>,
    mail: Option<&Mail>,
    notice: Option<&Notice>,
    channels: (bool, bool),
) -> Vec<String> {
    let (mailed, kept) = channels;
    let mut out = Vec::new();
    if let Some(subject) = subject
        && (subject.trim().is_empty() || subject.contains(['{', '}']) || subject.contains('\n'))
    {
        out.push(format!(
            "`subject = \"{subject}\"` is one line, and names no field: a mail's subject is fixed"
        ));
    }
    let Some(fields) = fields else {
        if mail.is_some() || notice.is_some() {
            out.push(
                "`[mail]` and `[notice]` are a notification's words, which need `[fields]`, what \
                 code gives it (empty when nothing)"
                    .to_owned(),
            );
        }
        return out;
    };
    let (fields, problems) = declared(fields);
    out.extend(problems);
    match (mail, mailed) {
        (Some(_), false) => out.push("`[mail]` is for a notification `via` mail".to_owned()),
        (Some(mail), true) => {
            for line in &mail.says {
                out.extend(line_problems("a line of `[mail]`", line, &fields, false));
            }
        }
        (None, _) => {}
    }
    match (notice, kept) {
        (Some(_), false) => out.push("`[notice]` is for a notification `via` app".to_owned()),
        (Some(notice), true) => {
            if let Some(title) = &notice.title {
                out.extend(line_problems("the notice's `title`", title, &fields, true));
            }
            for line in &notice.says {
                out.extend(line_problems("a line of `[notice]`", line, &fields, false));
            }
            if let Some(link) = &notice.link {
                if !link.starts_with('/') {
                    out.push(format!(
                        "the notice's `link = \"{link}\"` is a path of the app, from `/`"
                    ));
                }
                out.extend(line_problems("the notice's `link`", link, &fields, true));
            }
        }
        (None, _) => {}
    }
    out
}

/// The spec's words as TOML, after its other keys.
pub(crate) fn text(
    subject: Option<&str>,
    fields: Option<&BTreeMap<String, String>>,
    mail: Option<&Mail>,
    notice: Option<&Notice>,
) -> String {
    let mut out = String::new();
    if let Some(subject) = subject {
        out.push_str(&format!("subject = {}\n", entity::quote(subject)));
    }
    let Some(fields) = fields else { return out };
    out.push_str("\n[fields]\n");
    for (name, kind) in fields {
        out.push_str(&format!("{name} = {}\n", entity::quote(kind)));
    }
    let list = |lines: &[String]| {
        let quoted: Vec<String> = lines.iter().map(|line| entity::quote(line)).collect();
        format!("says = [{}]\n", quoted.join(", "))
    };
    if let Some(mail) = mail {
        out.push_str(&format!("\n[mail]\n{}", list(&mail.says)));
    }
    if let Some(notice) = notice {
        out.push_str("\n[notice]\n");
        if let Some(title) = &notice.title {
            out.push_str(&format!("title = {}\n", entity::quote(title)));
        }
        out.push_str(&list(&notice.says));
        if let Some(link) = &notice.link {
            out.push_str(&format!("link = {}\n", entity::quote(link)));
        }
    }
    out
}

/// The words `make:notification` writes for `fields`, each `<name>:<type>`:
/// the fields, a line of the mail and of the notice naming each, and the
/// notice's title, its subject.
///
/// # Errors
///
/// A field that is not `<name>:<type>`, or is named twice.
pub(crate) fn made(given: &[String], channels: (bool, bool)) -> Result<Made, String> {
    let mut fields = BTreeMap::new();
    let mut lines = Vec::new();
    for one in given {
        let Some((name, kind)) = one.split_once(':') else {
            return Err(format!("`--field {one}` is `<name>:<type>`, as `day:text`"));
        };
        if fields.insert(name.to_owned(), kind.to_owned()).is_some() {
            return Err(format!("`{name}` is named twice"));
        }
        lines.push(if kind == "lines" {
            format!("{{{name}}}")
        } else {
            format!("{}: {{{name}}}", rules::sentence(name))
        });
    }
    let (mailed, kept) = channels;
    let mail = mailed.then(|| Mail {
        says: lines.clone(),
    });
    let notice = kept.then_some(Notice {
        title: None,
        says: lines,
        link: None,
    });
    Ok(Made {
        fields,
        mail,
        notice,
    })
}

/// A Rust literal of `text`.
fn literal(text: &str) -> String {
    format!("{text:?}")
}

/// `line` as a Rust expression of a `String`, its fields read from `self`
/// but for those in `bound`, which are names of their own.
fn formatted(pieces: &[Piece], bound: &[&str]) -> String {
    let mut shape = String::new();
    let mut arguments = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(text) => shape.push_str(text),
            Piece::Field(name) if bound.contains(&name.as_str()) => {
                shape.push_str(&format!("{{{name}}}"));
            }
            Piece::Field(name) => {
                shape.push_str("{}");
                arguments.push(format!("self.{name}"));
            }
        }
    }
    if arguments.is_empty() && !pieces.iter().any(|piece| matches!(piece, Piece::Field(_))) {
        return format!("{}.to_owned()", literal(&shape));
    }
    let mut out = format!("format!({}", literal(&shape));
    for argument in arguments {
        out.push_str(&format!(", {argument}"));
    }
    out.push(')');
    out
}

/// A line of the notice as a Rust expression of a `Vec<String>`: none, one or
/// the list's lines.
fn notice_line(line: &str, fields: &[Declared<'_>]) -> String {
    let pieces = pieces(line).unwrap_or_default();
    let named: Vec<&Declared<'_>> = pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Field(name) => field(fields, name),
            Piece::Text(_) => None,
        })
        .collect();
    if let [one] = named.as_slice()
        && one.kind == "lines"
    {
        return format!("self.{}.clone()", one.name);
    }
    let mut optional: Vec<&str> = Vec::new();
    for one in named.iter().filter(|one| one.optional) {
        if !optional.contains(&one.name) {
            optional.push(one.name);
        }
    }
    let Some((first, rest)) = optional.split_first() else {
        return format!("vec![{}]", formatted(&pieces, &[]));
    };
    let mut chain = format!("self.{first}.iter()");
    let mut pattern = (*first).to_owned();
    for name in rest {
        chain.push_str(&format!(".zip(&self.{name})"));
        pattern = format!("({pattern}, {name})");
    }
    format!(
        "{chain}.map(|{pattern}| {}).collect()",
        formatted(&pieces, &optional)
    )
}

/// The notice's one line as a Rust expression of a `String`: its text, the
/// list's lines, or nothing when a field it names has none.
fn notice_alone(line: &str, fields: &[Declared<'_>]) -> String {
    let expression = notice_line(line, fields);
    if let Some(list) = expression.strip_suffix(".clone()") {
        format!("{list}.join(\"\\n\")")
    } else if let Some(one) = expression
        .strip_prefix("vec![")
        .and_then(|rest| rest.strip_suffix(']'))
    {
        one.to_owned()
    } else {
        let chain = expression.strip_suffix(".collect()").unwrap_or(&expression);
        format!("{chain}.collect::<String>()")
    }
}

/// HTML of `text`, escaped.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A line of the mail as the view's markup.
fn mail_line(line: &str, fields: &[Declared<'_>]) -> String {
    let pieces = pieces(line).unwrap_or_default();
    let mut markup = String::new();
    let mut optional = Vec::new();
    for piece in &pieces {
        match piece {
            Piece::Text(text) => markup.push_str(&escaped(text)),
            Piece::Field(name) => {
                match field(fields, name) {
                    Some(one) if one.kind == "lines" => {
                        return format!(
                            "{{% if {name} %}}<ul>{{% for line in {name} %}}<li>{{{{ line }}}}</li>\
                             {{% endfor %}}</ul>{{% endif %}}"
                        );
                    }
                    Some(one) if one.optional && !optional.contains(&one.name) => {
                        optional.push(one.name);
                    }
                    _ => {}
                }
                markup.push_str(&format!("{{{{ {name} }}}}"));
            }
        }
    }
    let shown = format!("<p>{markup}</p>");
    if optional.is_empty() {
        return shown;
    }
    let tests: Vec<String> = optional
        .iter()
        .map(|name| format!("{name} is not none"))
        .collect();
    format!("{{% if {} %}}{shown}{{% endif %}}", tests.join(" and "))
}

/// What the templates of a notification whose spec has `fields` are given;
/// its words were held by [`problems`] first.
pub(crate) fn words(
    subject: &str,
    fields: &BTreeMap<String, String>,
    mail: Option<&Mail>,
    notice: Option<&Notice>,
) -> Words {
    let (fields, _) = declared(fields);
    let says = mail.map(|mail| mail.says.as_slice()).unwrap_or_default();
    let mailed = |name: &str| {
        says.iter().any(|line| {
            pieces(line)
                .unwrap_or_default()
                .contains(&Piece::Field(name.to_owned()))
        })
    };
    let rust = |one: &Declared<'_>| {
        let base = TYPES
            .iter()
            .find(|(kind, _)| *kind == one.kind)
            .map_or("String", |(_, rust)| rust);
        if one.optional {
            format!("Option<{base}>")
        } else {
            base.to_owned()
        }
    };
    let title = notice
        .and_then(|notice| notice.title.as_deref())
        .map_or_else(|| literal(subject), whole);
    let lines: Vec<String> = notice
        .map(|notice| notice.says.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|line| notice_line(line, &fields))
        .collect();
    let told = notice
        .map(|notice| notice.says.as_slice())
        .unwrap_or_default();
    let body = match told {
        [] => None,
        [one] => Some(notice_alone(one, &fields)),
        _ => Some(format!("[{}].concat().join(\"\\n\")", lines.join(", "))),
    };
    Words {
        subject: literal(subject),
        heading: escaped(subject),
        mail: says.iter().map(|line| mail_line(line, &fields)).collect(),
        title,
        body,
        link: notice.and_then(|notice| notice.link.as_deref()).map(whole),
        fields: fields
            .iter()
            .map(|one| Shown {
                name: one.name.to_owned(),
                rust: rust(one),
                mailed: mailed(one.name),
                copied: one.kind == "number",
            })
            .collect(),
    }
}

/// A title or a link as a Rust expression: a literal, or a `format!`.
fn whole(line: &str) -> String {
    let pieces = pieces(line).unwrap_or_default();
    if pieces.iter().any(|piece| matches!(piece, Piece::Field(_))) {
        formatted(&pieces, &[])
    } else {
        literal(line)
    }
}
