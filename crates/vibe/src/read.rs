//! Reads a draft's TSX into a [`Draft`].

use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::ArrowFunctionBody;
use oxc_ast::ast::BindingPattern;
use oxc_ast::ast::CallExpression;
use oxc_ast::ast::Declaration;
use oxc_ast::ast::ExportDefaultDeclarationKind;
use oxc_ast::ast::Expression;
use oxc_ast::ast::FormalParameters;
use oxc_ast::ast::Function;
use oxc_ast::ast::IdentifierReference;
use oxc_ast::ast::ImportDeclaration;
use oxc_ast::ast::ImportDeclarationSpecifier;
use oxc_ast::ast::JSXAttributeItem;
use oxc_ast::ast::JSXAttributeName;
use oxc_ast::ast::JSXAttributeValue;
use oxc_ast::ast::JSXChild;
use oxc_ast::ast::JSXElement;
use oxc_ast::ast::JSXExpression;
use oxc_ast::ast::JSXFragment;
use oxc_ast::ast::Program;
use oxc_ast::ast::Statement;
use oxc_ast::ast::VariableDeclarationKind;
use oxc_ast_visit::Visit;
use oxc_ast_visit::walk;
use oxc_parser::Parser;
use oxc_span::GetSpan;
use oxc_span::SourceType;
use oxc_span::Span;

use crate::draft::Attribute;
use crate::draft::Child;
use crate::draft::Draft;
use crate::draft::Element;
use crate::draft::Import;
use crate::draft::Piece;
use crate::draft::Stated;
use crate::draft::Value;
use crate::fault::Fault;

/// Reads the draft `source`: the draft, when it has a page, and each
/// [`Fault`] of what is no part of one, such as a page's function that does
/// more than return.
pub(crate) fn read(source: &str) -> (Option<Draft>, Vec<Fault>) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    let wrong: Vec<Fault> = parsed
        .diagnostics
        .errors()
        .map(|error| {
            let at = error
                .labels
                .first()
                .map_or(0, |label| label.offset().try_into().unwrap_or(0));
            Fault::new(line(source, at), format!("this is not TSX: {error}"))
        })
        .collect();
    if !wrong.is_empty() {
        return (None, wrong);
    }
    let mut reader = Reader {
        source,
        comments: parsed
            .program
            .comments
            .iter()
            .map(|comment| (comment.attached_to, comment.span))
            .collect(),
        faults: Vec::new(),
        uses: BTreeSet::new(),
    };
    let draft = reader.program(&parsed.program);
    (draft, reader.faults)
}

/// The names the TSX `code`, an element or a statement, uses.
pub(crate) fn uses(code: &str) -> BTreeSet<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, code, SourceType::tsx()).parse();
    let mut seen = Seen::default();
    seen.visit_program(&parsed.program);
    seen.uses
}

/// The line the byte `at` of `source` is on.
fn line(source: &str, at: usize) -> usize {
    source
        .bytes()
        .take(at)
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

/// What a page's function is made of.
struct Body<'tree, 'a> {
    /// Its parameters.
    parameters: &'tree FormalParameters<'a>,
    /// Its statements; none for an arrow that is one expression.
    statements: &'tree [Statement<'a>],
    /// That expression.
    expression: Option<&'tree Expression<'a>>,
}

/// The reading of one draft.
struct Reader<'s> {
    /// The draft.
    source: &'s str,
    /// Its comments, each by the place of what it stands above.
    comments: Vec<(u32, Span)>,
    /// What is wrong so far.
    faults: Vec<Fault>,
    /// The names the page's own code uses, so far.
    uses: BTreeSet<String>,
}

impl Reader<'_> {
    /// The text of `span`.
    fn text(&self, span: Span) -> &str {
        self.source
            .get(byte(span.start)..byte(span.end))
            .unwrap_or_default()
    }

    /// What the string at `span` holds, as written between its quotes.
    fn quoted(&self, span: Span) -> &str {
        self.text(span).trim_matches(['"', '\''])
    }

    /// The line `span` starts on.
    fn line(&self, span: Span) -> usize {
        line(self.source, byte(span.start))
    }

    /// Says `says` of the line `span` starts on.
    fn fault(&mut self, span: Span, says: &str) {
        self.faults.push(Fault::new(self.line(span), says));
    }

    /// Reads the whole file; none when it has no page, which is then said.
    fn program(&mut self, program: &Program<'_>) -> Option<Draft> {
        let named = program.body.iter().find_map(|statement| match statement {
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::Identifier(name) => Some(name.name.to_string()),
                _ => None,
            },
            _ => None,
        });
        let mut imports = Vec::new();
        let mut stated = Vec::new();
        let mut page = None;
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => imports.push(self.import(import)),
                Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        page = self.page(&function_body(function)?);
                    }
                    ExportDefaultDeclarationKind::ArrowFunctionExpression(arrow) => {
                        page = self.page(&arrow_body(&arrow.params, &arrow.body));
                    }
                    ExportDefaultDeclarationKind::Identifier(_) => {}
                    _ => self.fault(
                        export.span,
                        "the default export is the page: `export default function Name() { … }`",
                    ),
                },
                Statement::ExportDeclaration(export) => {
                    self.declaration(export.span, &export.declaration, named.as_deref(), &mut stated, &mut page);
                }
                Statement::EmptyStatement(_) => {}
                other => match other.as_declaration() {
                    Some(declaration) => {
                        self.declaration(declaration.span(), declaration, named.as_deref(), &mut stated, &mut page);
                    }
                    None => self.fault(
                        other.span(),
                        "a draft holds imports, constants, types, components and the page; this is none of them",
                    ),
                },
            }
        }
        if page.is_none() && self.faults.is_empty() {
            self.faults.push(Fault::new(
                1,
                "the draft has no page: its default export is a function that returns the markup",
            ));
        }
        let (locals, root) = page?;
        Some(Draft {
            imports,
            stated,
            locals,
            uses: std::mem::take(&mut self.uses),
            root,
        })
    }

    /// Reads an import.
    fn import(&self, import: &ImportDeclaration<'_>) -> Import {
        let mut names = Vec::new();
        let mut plain = true;
        for specifier in import.specifiers.iter().flatten() {
            let local = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(one) => {
                    plain &= one.imported.name() == one.local.name;
                    &one.local
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(one) => {
                    plain = false;
                    &one.local
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(one) => {
                    plain = false;
                    &one.local
                }
            };
            names.push(local.name.to_string());
        }
        Import {
            line: self.line(import.span),
            module: self.quoted(import.source.span).to_owned(),
            text: self.text(import.span).to_owned(),
            names,
            plain,
        }
    }

    /// Reads the declaration of the statement `whole`: the page, when it has
    /// the name `named`, and one of the others otherwise.
    fn declaration(
        &mut self,
        whole: Span,
        declaration: &Declaration<'_>,
        named: Option<&str>,
        stated: &mut Vec<Stated>,
        page: &mut Option<(Vec<String>, Element)>,
    ) {
        let name = match declaration {
            Declaration::VariableDeclaration(all) => match all.declarations.as_slice() {
                [one] if all.kind == VariableDeclarationKind::Const => match &one.id {
                    BindingPattern::BindingIdentifier(name) => Some(name.name.to_string()),
                    _ => None,
                },
                _ => None,
            },
            Declaration::FunctionDeclaration(function) => {
                function.id.as_ref().map(|name| name.name.to_string())
            }
            Declaration::TSTypeAliasDeclaration(alias) => Some(alias.id.name.to_string()),
            Declaration::TSInterfaceDeclaration(interface) => Some(interface.id.name.to_string()),
            _ => None,
        };
        let Some(name) = name else {
            return self.fault(
                declaration.span(),
                "a draft declares each constant, type, function and component by itself and by one name, with `const`, `type`, `interface` or `function`",
            );
        };
        if named == Some(name.as_str()) {
            let body = match declaration {
                Declaration::FunctionDeclaration(function) => function_body(function),
                Declaration::VariableDeclaration(all) => all
                    .declarations
                    .first()
                    .and_then(|one| one.init.as_ref())
                    .and_then(|init| match init {
                        Expression::ArrowFunctionExpression(arrow) => {
                            Some(arrow_body(&arrow.params, &arrow.body))
                        }
                        Expression::FunctionExpression(function) => function_body(function),
                        _ => None,
                    }),
                _ => None,
            };
            match body {
                Some(body) => *page = self.page(&body),
                None => self.fault(declaration.span(), "the page is a function"),
            }
            return;
        }
        let mut seen = Seen::default();
        seen.visit_declaration(declaration);
        seen.uses.remove(&name);
        let elements = seen
            .elements
            .iter()
            .map(|(span, tag)| (self.line(*span), tag.clone()))
            .collect::<Vec<_>>();
        let line = self.line(declaration.span());
        if !elements.is_empty() && !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return self.faults.push(Fault::new(
                line,
                format!(
                    "`{name}` holds markup and is no component; a component is a function with a capital letter"
                ),
            ));
        }
        let comment = self
            .comments
            .iter()
            .filter(|(at, _)| *at == whole.start)
            .map(|(_, span)| self.text(*span).to_owned())
            .reduce(|above, below| format!("{above}\n{below}"));
        stated.push(Stated {
            line,
            name,
            comment,
            text: self.text(declaration.span()).to_owned(),
            uses: seen.uses,
            elements,
        });
    }

    /// Reads the page's function: its constants, and what it returns.
    fn page(&mut self, body: &Body<'_, '_>) -> Option<(Vec<String>, Element)> {
        if !body.parameters.items.is_empty() || body.parameters.rest.is_some() {
            self.fault(
                body.parameters.span,
                "a draft is given nothing: write its sample data as constants above the page",
            );
        }
        let mut locals = Vec::new();
        let mut returned = body.expression;
        for statement in body.statements {
            match statement {
                Statement::VariableDeclaration(all) if all.kind == VariableDeclarationKind::Const => {
                    let before = self.faults.len();
                    let pieces = self.pieces(all.span, |splitter| splitter.visit_variable_declaration(all));
                    match pieces.as_slice() {
                        [Piece::Text(text)] => locals.push(text.clone()),
                        _ if self.faults.len() > before => {}
                        _ => self.fault(
                            all.span,
                            "a constant of the page holds markup; write the markup where it stands",
                        ),
                    }
                }
                Statement::ReturnStatement(one) => returned = one.argument.as_ref(),
                other => self.fault(
                    other.span(),
                    "a page holds constants and what it returns, and does nothing else; what it must do goes in a component of its own, declared in this file",
                ),
            }
        }
        match returned.map(Expression::without_parentheses) {
            Some(Expression::JSXElement(element)) => {
                let root = self.element(element);
                Some((locals, root))
            }
            Some(Expression::JSXFragment(fragment)) => {
                let root = self.fragment(fragment);
                Some((locals, root))
            }
            _ => {
                self.fault(body.parameters.span, "the page returns no markup");
                None
            }
        }
    }

    /// Reads an element.
    fn element(&mut self, element: &JSXElement<'_>) -> Element {
        let opening = &element.opening_element;
        let mut attributes = Vec::new();
        for item in &opening.attributes {
            let JSXAttributeItem::Attribute(one) = item else {
                self.fault(item.span(), "write each attribute out, in place of `{...}`");
                continue;
            };
            let name = match &one.name {
                JSXAttributeName::Identifier(name) => name.name.to_string(),
                JSXAttributeName::NamespacedName(name) => self.text(name.span).to_owned(),
            };
            let value = match &one.value {
                None => Value::Set,
                Some(JSXAttributeValue::StringLiteral(text)) => {
                    Value::Text(self.quoted(text.span).replace('"', "&quot;"))
                }
                Some(JSXAttributeValue::ExpressionContainer(code)) => {
                    if let [Piece::Text(text)] = self.code(&code.expression).as_slice() {
                        Value::Code(text.clone())
                    } else {
                        self.fault(
                            one.span,
                            "an attribute holds markup; write the markup where it stands",
                        );
                        continue;
                    }
                }
                Some(_) => {
                    self.fault(
                        one.span,
                        "an attribute holds markup; write the markup where it stands",
                    );
                    continue;
                }
            };
            attributes.push(Attribute { name, value });
        }
        Element {
            line: self.line(element.span),
            tag: self.text(opening.name.span()).to_owned(),
            attributes,
            children: self.children(&element.children),
        }
    }

    /// Reads a fragment, as an element with no tag.
    fn fragment(&mut self, fragment: &JSXFragment<'_>) -> Element {
        Element {
            line: self.line(fragment.span),
            tag: String::new(),
            attributes: Vec::new(),
            children: self.children(&fragment.children),
        }
    }

    /// Reads what an element holds. A fragment's children stand for it.
    fn children(&mut self, children: &[JSXChild<'_>]) -> Vec<Child> {
        let mut out = Vec::new();
        for child in children {
            match child {
                JSXChild::Text(text) => {
                    let text = joined(self.text(text.span));
                    if !text.is_empty() {
                        out.push(Child::Text(text));
                    }
                }
                JSXChild::Element(element) => out.push(Child::Element(self.element(element))),
                JSXChild::Fragment(fragment) => out.extend(self.children(&fragment.children)),
                JSXChild::ExpressionContainer(code) => match &code.expression {
                    JSXExpression::EmptyExpression(_) => {}
                    JSXExpression::StringLiteral(text)
                        if self.quoted(text.span).trim().is_empty() =>
                    {
                        out.push(Child::Text(" ".to_owned()));
                    }
                    expression => {
                        let pieces = self.code(expression);
                        out.push(Child::Code(pieces));
                    }
                },
                JSXChild::Spread(spread) => {
                    self.fault(spread.span, "write each child out, in place of `{...}`");
                }
            }
        }
        out
    }

    /// Reads code: what it says, and the elements in it.
    fn code(&mut self, code: &JSXExpression<'_>) -> Vec<Piece> {
        self.pieces(code.span(), |splitter| splitter.visit_jsx_expression(code))
    }

    /// The text of `span` with each outermost element taken out of it, which
    /// `visit` finds.
    fn pieces(&mut self, span: Span, visit: impl FnOnce(&mut Splitter<'_, '_>)) -> Vec<Piece> {
        let mut splitter = Splitter {
            reader: self,
            found: Vec::new(),
        };
        visit(&mut splitter);
        let found = splitter.found;
        let mut out = Vec::new();
        let mut at = span.start;
        for (hole, element) in found {
            let before = self.text(Span::new(at, hole.start));
            if !before.is_empty() {
                out.push(Piece::Text(before.to_owned()));
            }
            out.push(Piece::Element(element));
            at = hole.end;
        }
        let after = self.text(Span::new(at, span.end));
        if !after.is_empty() {
            out.push(Piece::Text(after.to_owned()));
        }
        out
    }
}

/// A byte's place, as the parser counts them.
fn byte(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

/// What the function `function` is made of; none when it has no body.
fn function_body<'tree, 'a>(function: &'tree Function<'a>) -> Option<Body<'tree, 'a>> {
    Some(Body {
        parameters: &function.params,
        statements: &function.body.as_ref()?.statements,
        expression: None,
    })
}

/// What an arrow function is made of.
fn arrow_body<'tree, 'a>(
    parameters: &'tree FormalParameters<'a>,
    body: &'tree ArrowFunctionBody<'a>,
) -> Body<'tree, 'a> {
    match body {
        ArrowFunctionBody::FunctionBody(block) => Body {
            parameters,
            statements: &block.statements,
            expression: None,
        },
        other => Body {
            parameters,
            statements: &[],
            expression: other.as_expression(),
        },
    }
}

/// Text between two elements, as React reads it: a break and the white space
/// around it are one space, or none at either end.
fn joined(raw: &str) -> String {
    let lines: Vec<&str> = raw.split('\n').collect();
    let last = lines.len() - 1;
    let kept: Vec<&str> = lines
        .iter()
        .enumerate()
        .map(|(nth, line)| {
            let line = if nth == 0 { line } else { line.trim_start() };
            if nth == last { line } else { line.trim_end() }
        })
        .filter(|line| !line.is_empty())
        .collect();
    kept.join(" ")
}

/// Takes the outermost elements out of code, and notes the names the rest
/// uses.
struct Splitter<'reader, 's> {
    /// What reads each element.
    reader: &'reader mut Reader<'s>,
    /// The elements, in order.
    found: Vec<(Span, Element)>,
}

impl<'a> Visit<'a> for Splitter<'_, '_> {
    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        let element = self.reader.element(it);
        self.found.push((it.span, element));
    }

    fn visit_jsx_fragment(&mut self, it: &JSXFragment<'a>) {
        let element = self.reader.fragment(it);
        self.found.push((it.span, element));
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.reader.uses.insert(it.name.to_string());
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        let callee = self.reader.text(it.callee.span());
        let name = callee.rsplit('.').next().unwrap_or_default();
        let hook = name
            .strip_prefix("use")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
        if hook {
            let says = format!(
                "`{name}`: a page keeps no state; put what changes in a component of its own, declared in this file"
            );
            self.reader.fault(it.span, &says);
        }
        walk::walk_call_expression(self, it);
    }
}

/// The names a declaration uses, and the elements it holds.
#[derive(Default)]
struct Seen {
    /// The names.
    uses: BTreeSet<String>,
    /// The elements.
    elements: Vec<(Span, String)>,
}

impl<'a> Visit<'a> for Seen {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.uses.insert(it.name.to_string());
    }

    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        let name = &it.opening_element.name;
        self.elements.push((it.span, name.to_string()));
        walk::walk_jsx_element(self, it);
    }

    fn visit_jsx_fragment(&mut self, it: &JSXFragment<'a>) {
        self.elements.push((it.span, String::new()));
        walk::walk_jsx_fragment(self, it);
    }
}
