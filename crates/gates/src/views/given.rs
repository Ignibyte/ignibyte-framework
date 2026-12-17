//! What the app's Rust gives its templates: the pages and the mails, each with
//! the fields of its struct, and the calls of `view` beside them.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use proc_macro2::Delimiter;
use proc_macro2::TokenStream;
use proc_macro2::TokenTree;
use syn::Attribute;
use syn::Expr;
use syn::ExprLit;
use syn::Field;
use syn::Fields;
use syn::ImplItem;
use syn::Item;
use syn::ItemImpl;
use syn::ItemStruct;
use syn::Lit;
use syn::LitStr;
use syn::Meta;
use syn::Type;
use syn::punctuated::Punctuated;
use syn::token::Comma;

use crate::error::Error;
use crate::files;

/// The trait a page's struct has.
const PAGE: &str = "Page";

/// The constant of it that names the template.
const VIEW: &str = "VIEW";

/// The struct of what every page is given, in the page's own module.
const SHARED: &str = "Shared";

/// The module that draws the pages, which may call `view`.
const DRAWS: &str = "src/page";

/// A template the Rust names, and what it gives it.
#[derive(Debug)]
pub(super) struct Given {
    /// The template, as `auth.sign-in`.
    pub(super) view: String,
    /// The struct.
    pub(super) by: String,
    /// The file of the struct, relative to the root.
    pub(super) path: PathBuf,
    /// The line that names the template.
    pub(super) line: usize,
    /// The fields.
    pub(super) names: BTreeSet<String>,
    /// Whether it is a page, which is given what every page is.
    pub(super) is_page: bool,
}

/// What the Rust gives.
#[derive(Debug, Default)]
pub(super) struct All {
    /// The pages and the mails.
    pub(super) given: Vec<Given>,
    /// What every page is given.
    pub(super) shared: BTreeSet<String>,
    /// Each call of `view` outside the page's own module.
    pub(super) loose: Vec<(PathBuf, usize)>,
}

/// What the Rust of the app at `root`, and of its modules, gives.
///
/// # Errors
///
/// [`Error::Read`] when a file cannot be read, and [`Error::Parse`] when one is
/// not Rust.
pub(super) fn all(root: &Path) -> Result<All, Error> {
    let mut out = All::default();
    for path in files::sources(root)? {
        let file = syn::parse_file(&files::read(&path)?).map_err(|cause| Error::Parse {
            path: path.clone(),
            source: cause,
        })?;
        let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        let is_drawing = relative.starts_with(DRAWS);
        if !is_drawing {
            let mut lines = Vec::new();
            calls(files::tokens(&path)?, &mut lines);
            out.loose
                .extend(lines.into_iter().map(|line| (relative.clone(), line)));
        }
        let structs: BTreeMap<String, &ItemStruct> = file
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Struct(item) => Some((item.ident.to_string(), item)),
                _ => None,
            })
            .collect();
        if is_drawing && let Some(shared) = structs.get(SHARED) {
            out.shared.extend(names(shared));
        }
        for (name, item) in &structs {
            if let Some(view) = argument(&item.attrs, "mail", "view") {
                out.given.push(Given {
                    line: view.span().start().line,
                    view: view.value(),
                    by: name.clone(),
                    path: relative.clone(),
                    names: names(item),
                    is_page: false,
                });
            }
        }
        for item in &file.items {
            let Item::Impl(item) = item else { continue };
            let Some((name, view)) = page(item) else {
                continue;
            };
            out.given.push(Given {
                line: view.span().start().line,
                view: view.value(),
                names: structs
                    .get(&name)
                    .map(|item| names(item))
                    .unwrap_or_default(),
                by: name,
                path: relative.clone(),
                is_page: true,
            });
        }
    }
    Ok(out)
}

/// The struct `item` makes a page, and the template it names; none for another
/// `impl`.
fn page(item: &ItemImpl) -> Option<(String, &LitStr)> {
    let (of, _) = item.trait_.as_ref()?;
    if of.segments.last()?.ident != PAGE {
        return None;
    }
    let Type::Path(named) = item.self_ty.as_ref() else {
        return None;
    };
    let view = item.items.iter().find_map(|item| match item {
        ImplItem::Const(item) if item.ident == VIEW => text(&item.expr),
        _ => None,
    })?;
    Some((named.path.segments.last()?.ident.to_string(), view))
}

/// The text `expression` is; none when it is something else.
fn text(expression: &Expr) -> Option<&LitStr> {
    match expression {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text),
            ..
        }) => Some(text),
        _ => None,
    }
}

/// The text `attributes` give `name` in `#[of(name = "…")]`; none when they give
/// it none.
fn argument(attributes: &[Attribute], of: &str, name: &str) -> Option<LitStr> {
    attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident(of))
        // What does not read is the attribute's own macro's to refuse.
        .filter_map(|attribute| {
            let list = Punctuated::<Meta, Comma>::parse_terminated;
            attribute.parse_args_with(list).ok()
        })
        .flatten()
        .find_map(|meta| match meta {
            Meta::NameValue(pair) if pair.path.is_ident(name) => text(&pair.value).cloned(),
            _ => None,
        })
}

/// The names serde gives the fields of `item`.
fn names(item: &ItemStruct) -> BTreeSet<String> {
    let Fields::Named(fields) = &item.fields else {
        return BTreeSet::new();
    };
    fields.named.iter().filter_map(named).collect()
}

/// The name serde gives `field`: its own, or the one a `rename` says.
fn named(field: &Field) -> Option<String> {
    argument(&field.attrs, "serde", "rename")
        .map(|name| name.value())
        .or_else(|| field.ident.as_ref().map(ToString::to_string))
}

/// Collects the line of each call of the function `view` in `stream`.
fn calls(stream: TokenStream, out: &mut Vec<usize>) {
    let trees: Vec<TokenTree> = stream.into_iter().collect();
    let mut before: Option<&TokenTree> = None;
    for (at, tree) in trees.iter().enumerate() {
        if let TokenTree::Group(group) = tree {
            calls(group.stream(), out);
        }
        if let TokenTree::Ident(ident) = tree
            && ident == "view"
            && matches!(trees.get(at + 1), Some(TokenTree::Group(group))
                if group.delimiter() == Delimiter::Parenthesis)
            && !matches!(before, Some(TokenTree::Punct(punct)) if punct.as_char() == '.')
            && !matches!(before, Some(TokenTree::Ident(word)) if word == "fn")
        {
            out.push(ident.span().start().line);
        }
        before = Some(tree);
    }
}
