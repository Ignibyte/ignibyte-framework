//! What a component's file gives a page: the components it exports, and the
//! props each takes. The file is the one description of them, so a page's
//! spec is held to the code it will be drawn with.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::Declaration;
use oxc_ast::ast::ExportDefaultDeclarationKind;
use oxc_ast::ast::FormalParameters;
use oxc_ast::ast::Function;
use oxc_ast::ast::PropertyKey;
use oxc_ast::ast::Statement;
use oxc_ast::ast::TSInterfaceDeclaration;
use oxc_ast::ast::TSSignature;
use oxc_ast::ast::TSType;
use oxc_ast::ast::TSTypeName;
use oxc_parser::Parser;
use oxc_span::SourceType;

/// What a component takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Takes {
    /// The props its file names, each with whether a page must give it.
    pub props: BTreeMap<String, bool>,
    /// Whether it takes others as well: those of an element, or of a type
    /// its file does not spell out.
    pub open: bool,
    /// Those of its props that are an icon's name.
    pub icons: BTreeSet<String>,
}

impl Takes {
    /// Adds what `other` takes.
    fn join(&mut self, other: Self) {
        self.props.extend(other.props);
        self.open |= other.open;
        self.icons.extend(other.icons);
    }
}

/// The components the file `source` declares with a capital letter, by name,
/// each with what it takes. None for a file that is not TSX.
#[must_use]
pub fn library(source: &str) -> BTreeMap<String, Takes> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    let mut types = Types::default();
    let mut functions: Vec<&Function<'_>> = Vec::new();
    for statement in &parsed.program.body {
        match statement {
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(function) =
                    &export.declaration
                {
                    functions.push(function);
                }
            }
            Statement::ExportDeclaration(export) => {
                declared(&export.declaration, &mut types, &mut functions);
            }
            other => {
                if let Some(declaration) = other.as_declaration() {
                    declared(declaration, &mut types, &mut functions);
                }
            }
        }
    }
    functions
        .into_iter()
        .filter_map(|function| {
            let name = function.id.as_ref()?.name.to_string();
            name.starts_with(|c: char| c.is_ascii_uppercase())
                .then(|| (name, types.parameters(&function.params)))
        })
        .collect()
}

/// Puts `declaration` with the types or the functions of its file.
fn declared<'tree, 'a>(
    declaration: &'tree Declaration<'a>,
    types: &mut Types<'tree, 'a>,
    functions: &mut Vec<&'tree Function<'a>>,
) {
    match declaration {
        Declaration::FunctionDeclaration(function) => functions.push(function),
        Declaration::TSInterfaceDeclaration(interface) => {
            types
                .interfaces
                .insert(interface.id.name.to_string(), interface);
        }
        Declaration::TSTypeAliasDeclaration(alias) => {
            types
                .aliases
                .insert(alias.id.name.to_string(), &alias.type_annotation);
        }
        _ => {}
    }
}

/// The types a file declares.
#[derive(Default)]
struct Types<'tree, 'a> {
    /// Its interfaces, by name.
    interfaces: BTreeMap<String, &'tree TSInterfaceDeclaration<'a>>,
    /// Its other types, by name.
    aliases: BTreeMap<String, &'tree TSType<'a>>,
}

impl Types<'_, '_> {
    /// What a function with `parameters` takes as a component.
    fn parameters(&self, parameters: &FormalParameters<'_>) -> Takes {
        let Some(first) = parameters.items.first() else {
            return Takes::default();
        };
        match &first.type_annotation {
            Some(annotation) => self.of(&annotation.type_annotation, 0),
            None => Takes {
                open: true,
                ..Takes::default()
            },
        }
    }

    /// What `given` names, `depth` types in. A type that names itself ends at
    /// `DEEPEST`.
    fn of(&self, given: &TSType<'_>, depth: usize) -> Takes {
        /// How many types one may name through another.
        const DEEPEST: usize = 8;
        let open = Takes {
            open: true,
            ..Takes::default()
        };
        if depth > DEEPEST {
            return open;
        }
        match given {
            TSType::TSTypeLiteral(literal) => members(&literal.members),
            TSType::TSIntersectionType(all) => {
                let mut out = Takes::default();
                for one in &all.types {
                    out.join(self.of(one, depth + 1));
                }
                out
            }
            TSType::TSTypeReference(reference) => {
                let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                    return open;
                };
                let name = name.name.as_str();
                if let Some(interface) = self.interfaces.get(name) {
                    let mut out = members(&interface.body.body);
                    out.open |= !interface.extends.is_empty();
                    out
                } else if let Some(alias) = self.aliases.get(name) {
                    self.of(alias, depth + 1)
                } else {
                    open
                }
            }
            _ => open,
        }
    }
}

/// Whether `ty` is the type `icons.ts` gives an icon's name.
fn is_icon_name(ty: &TSType<'_>) -> bool {
    matches!(ty, TSType::TSTypeReference(named)
        if matches!(&named.type_name, TSTypeName::IdentifierReference(name) if name.name == "IconName"))
}

/// The props `signatures` name.
fn members(signatures: &[TSSignature<'_>]) -> Takes {
    let mut out = Takes::default();
    for signature in signatures {
        match signature {
            TSSignature::TSPropertySignature(property) => {
                // One named in quotes is judged by the type checker alone.
                let PropertyKey::StaticIdentifier(name) = &property.key else {
                    out.open = true;
                    continue;
                };
                let name = name.name.to_string();
                if property
                    .type_annotation
                    .as_ref()
                    .is_some_and(|ty| is_icon_name(&ty.type_annotation))
                {
                    out.icons.insert(name.clone());
                }
                out.props.insert(name, !property.optional);
            }
            _ => out.open = true,
        }
    }
    out
}
