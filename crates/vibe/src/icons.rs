//! The icons an app may name: lucide's, by the names its package gives them.
//! A name is judged here, so a spec and a draft are held to the set with no
//! package installed.

use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::JSXAttribute;
use oxc_ast::ast::JSXElementName;
use oxc_ast::ast::JSXOpeningElement;
use oxc_ast::ast::ObjectProperty;
use oxc_ast::ast::StringLiteral;
use oxc_ast_visit::Visit;
use oxc_ast_visit::walk;
use oxc_parser::Parser;
use oxc_span::SourceType;

/// An icon a line: its name, then each older name its package still exports it
/// by. `just icons` writes it from the package.
const NAMES: &str = include_str!("icons.txt");

/// How many names are told to someone whose own is none.
const NEAR: usize = 5;

/// Each icon's name with its older ones.
fn all() -> impl Iterator<Item = (&'static str, std::str::SplitWhitespace<'static>)> {
    NAMES.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        Some((words.next()?, words))
    })
}

/// `name` as the package's own components are named: `circle-user` is
/// `CircleUser`.
fn pascal(name: &str) -> String {
    name.split('-')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + letters.as_str()
            })
        })
        .collect()
}

/// Whether `name` is an icon's.
#[must_use]
pub fn is_icon(name: &str) -> bool {
    all().any(|(icon, _)| icon == name)
}

/// The component the package exports the icon `name` as. Each is also exported
/// without `Icon`, which for some is a name JavaScript has: `Map`.
#[must_use]
pub fn icon_component(name: &str) -> String {
    format!("{}Icon", pascal(name))
}

/// The icons whose names are nearest to `name`, which is none: the one that had
/// it before, or those that share the most words with it.
#[must_use]
pub fn near(name: &str) -> Vec<&'static str> {
    if let Some(icon) = drawn(&pascal(name)) {
        return vec![icon];
    }
    let asked: Vec<&str> = name.split('-').filter(|word| !word.is_empty()).collect();
    let mut found: Vec<(usize, usize, &'static str)> = all()
        .filter_map(|(icon, _)| {
            let shared = icon.split('-').filter(|word| asked.contains(word)).count();
            (shared > 0).then_some((shared, icon.len(), icon))
        })
        .collect();
    found.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
    found
        .into_iter()
        .take(NEAR)
        .map(|(_, _, icon)| icon)
        .collect()
}

/// The icon the component `name` of the package draws, by any name it is
/// exported as; none for what is no icon.
pub(crate) fn drawn(name: &str) -> Option<&'static str> {
    let of = |name: &str| {
        all().find_map(|(icon, mut older)| {
            (pascal(icon) == name || older.any(|older| older == name)).then_some(icon)
        })
    };
    of(name)
        .or_else(|| of(name.strip_suffix("Icon")?))
        .or_else(|| of(name.strip_prefix("Lucide")?))
}

/// The icons the TSX file `source` names: in an `icon` prop, in the `name` of an
/// `Icon`, and in an `icon` of a value it holds. A word that is no icon's is
/// left out, since the type checker refuses it there.
#[must_use]
pub fn icons(source: &str) -> BTreeSet<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    let mut named = Named::default();
    named.visit_program(&parsed.program);
    named.icons
}

/// The icons met so far in one file.
#[derive(Debug, Default)]
struct Named {
    /// Their names.
    icons: BTreeSet<String>,
    /// Whether the element whose attributes are read is an `Icon`.
    is_icon: bool,
    /// Whether what is read is an icon's name.
    is_name: bool,
}

impl<'a> Visit<'a> for Named {
    fn visit_jsx_opening_element(&mut self, element: &JSXOpeningElement<'a>) {
        let before = self.is_icon;
        self.is_icon = match &element.name {
            JSXElementName::Identifier(name) => name.name == "Icon",
            JSXElementName::IdentifierReference(name) => name.name == "Icon",
            _ => false,
        };
        walk::walk_jsx_opening_element(self, element);
        self.is_icon = before;
    }

    fn visit_jsx_attribute(&mut self, attribute: &JSXAttribute<'a>) {
        let before = self.is_name;
        self.is_name |=
            attribute.is_identifier("icon") || (self.is_icon && attribute.is_identifier("name"));
        walk::walk_jsx_attribute(self, attribute);
        self.is_name = before;
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        let before = self.is_name;
        self.is_name |= property.key.is_specific_static_name("icon");
        walk::walk_object_property(self, property);
        self.is_name = before;
    }

    fn visit_string_literal(&mut self, text: &StringLiteral<'a>) {
        if let Some(name) = text
            .value
            .as_str()
            .filter(|name| self.is_name && is_icon(name))
        {
            self.icons.insert(name.to_owned());
        }
    }
}
