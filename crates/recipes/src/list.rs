//! Lists: the `[list]` table of a page's spec and of an entity's, and the
//! `list` recipe. `ignibyte make:list <Name> --entity <Entity>` gives the app
//! a page that lists an entity's rows, beside its crud or with none, so its
//! path, its link and who may open it are the page's. An entity's own table
//! says the same of its crud's list. The query of both is generated, in the same
//! words ([`Half`]).

use serde::Deserialize;
use serde::Serialize;

use crate::crud;
use crate::crud::Input;
use crate::crud::Listed;
use crate::crud::Private;
use crate::crud::Reference;
use crate::entity;
use crate::entity::Field;
use crate::entity::Spec;
use crate::entity::Type;
use crate::members;
use crate::module;
use crate::page::Page;
use crate::role::Access;

/// The rows on one page when the spec does not say.
const PER_PAGE: u32 = 20;

/// The most rows one page may have.
const MOST: u32 = 100;

/// The order when the spec does not say: the newest first.
const NEWEST: &str = "created_at:desc";

/// The names in a list's query string that no filter may have.
const ASKED: [&str; 4] = ["search", "page", "sort", "order"];

/// The total that is the number of rows.
const COUNT: &str = "count";

/// What a total that adds a field up starts with.
const SUM: &str = "sum:";

/// The `[list]` table of a page's spec, or of an entity's for its crud.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct List {
    /// The entity whose rows a page lists; none in an entity's own.
    entity: Option<String>,
    /// The fields that are its columns, in order; the ones an entity's pages
    /// can show in a cell when left out.
    #[serde(default)]
    columns: Vec<String>,
    /// The fields a search reads; each that is text when left out.
    search: Option<Vec<String>>,
    /// The fields a visitor may narrow it by.
    #[serde(default)]
    filters: Vec<String>,
    /// The columns a visitor may order it by.
    #[serde(default)]
    sort: Vec<String>,
    /// What is said of every row that matches: `count`, or `sum:<field>`.
    #[serde(default)]
    totals: Vec<String>,
    /// The field it is ordered by, and `:desc` for the largest first.
    #[serde(default = "newest")]
    order: String,
    /// The rows on one page.
    #[serde(default = "rows")]
    per_page: u32,
}

/// The order of a list that names none.
fn newest() -> String {
    NEWEST.to_owned()
}

/// The rows on one page of a list that does not say.
const fn rows() -> u32 {
    PER_PAGE
}

/// The list of an entity that says nothing of its own.
impl Default for List {
    fn default() -> Self {
        Self {
            entity: None,
            columns: Vec::new(),
            search: None,
            filters: Vec::new(),
            sort: Vec::new(),
            totals: Vec::new(),
            order: newest(),
            per_page: rows(),
        }
    }
}

/// What `make:list` was given beside a page's own arguments.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// `--entity`.
    pub(crate) entity: Option<&'given str>,
    /// Each `--column`.
    pub(crate) columns: Vec<String>,
    /// Each `--search`.
    pub(crate) search: Vec<String>,
    /// Each `--filter`.
    pub(crate) filters: Vec<String>,
    /// Each `--sort`.
    pub(crate) sort: Vec<String>,
    /// Each `--total`.
    pub(crate) totals: Vec<String>,
    /// `--order`.
    pub(crate) order: Option<&'given str>,
    /// `--per-page`.
    pub(crate) per_page: Option<&'given str>,
}

/// What the recipe's templates are given.
#[derive(Debug, Serialize)]
pub(crate) struct View<'page> {
    /// The page.
    #[serde(flatten)]
    page: &'page Page,
    /// The list.
    list: Half,
    /// The name of what is asked of it: `Asked`.
    asked: &'static str,
    /// The type of the signed-in user.
    user: &'static str,
    /// Whether the query is given a user it has no use for; only a crud's is.
    shared: bool,
    /// The fields the list names, each once.
    fields: Vec<Constant>,
    /// Whether one of them is a number.
    units: bool,
    /// Whether one of them is one of the app's roles.
    roles: bool,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The models the Rust file names, as a `use` list.
    models: String,
}

/// A field of a list, as the constant a generated file has of it.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
struct Constant {
    /// Its name.
    constant: String,
    /// What it is.
    said: String,
}

/// What a generated list is made of, for a page's and for a crud's.
#[derive(Debug, Serialize)]
pub(crate) struct Half {
    /// The entity's model: `Task`.
    model: String,
    /// The column naming a row's owner, whose rows alone are listed; none
    /// when every row is.
    owned: Option<String>,
    /// The filter that keeps the rows anyone may see, of a list for anyone;
    /// none when it lists every row.
    public: Option<String>,
    /// The `enum` that filter names.
    kept: Option<String>,
    /// The condition a search adds; none when there is nothing to search.
    searched: Option<String>,
    /// The columns.
    columns: Vec<Input>,
    /// The references among the columns, which a row is sent the names of.
    related: Vec<Reference>,
    /// The fields of them, and of what it is narrowed by and adds up, that
    /// not everyone who opens its page may see.
    pub(crate) private: Vec<Private>,
    /// Whether one of them is in a row.
    hides: bool,
    /// The fields it may be narrowed by.
    filters: Vec<Filter>,
    /// The columns it may be ordered by.
    sorts: Vec<String>,
    /// What is added up.
    sums: Vec<Sum>,
    /// Whether the number of rows is said.
    counted: bool,
    /// The column the rows are ordered by.
    by: String,
    /// Whether the largest is first.
    descending: bool,
    /// The rows on one page.
    per_page: u32,
}

/// One field a list may be narrowed by.
#[derive(Debug, Serialize)]
struct Filter {
    /// The field.
    #[serde(flatten)]
    input: Input,
    /// What the query string holds for it: its value, or the two ends of a
    /// range.
    parts: Vec<Part>,
    /// Whether its choices are the values the rows have.
    worded: bool,
    /// The other entity's rows its choices are; none for no reference.
    chosen: Option<Reference>,
}

/// One value of the query string a list is narrowed by.
#[derive(Debug, Serialize)]
struct Part {
    /// Its name there: `price_from`.
    name: String,
    /// Its type.
    rust: String,
    /// What is kept of the one given, to follow its name: what the database
    /// would refuse is dropped.
    kept: &'static str,
    /// How a column is held to it.
    held: &'static str,
    /// The value, as that takes it.
    value: &'static str,
}

/// One field that is added up.
#[derive(Debug, Serialize)]
struct Sum {
    /// The field.
    #[serde(flatten)]
    input: Input,
    /// The type its sum has.
    summed: &'static str,
}

/// How a visitor may narrow a list by a field of a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Narrowing {
    /// To one value.
    Value,
    /// From one to another.
    Range,
}

/// How a list is narrowed by a field of type `ty`; none when it is not.
const fn narrowing(ty: Type) -> Option<Narrowing> {
    match ty {
        Type::Enum | Type::Bool | Type::String | Type::Reference => Some(Narrowing::Value),
        Type::Int | Type::Bigint | Type::Decimal | Type::Date | Type::Time => {
            Some(Narrowing::Range)
        }
        Type::Text | Type::Datetime | Type::Json | Type::File | Type::Files => None,
    }
}

/// The type of a sum over a field of type `ty`, which the database widens;
/// none for what is not added up.
const fn summed(ty: Type) -> Option<&'static str> {
    match ty {
        Type::Int => Some("i64"),
        Type::Bigint | Type::Decimal => Some("Decimal"),
        _ => None,
    }
}

/// Whether the rows can be ordered by a field of type `ty`.
const fn is_ordered(ty: Type) -> bool {
    !matches!(
        ty,
        Type::Text | Type::Json | Type::Reference | Type::File | Type::Files
    )
}

/// What the query string holds for a filter by the field `name` of `spec`,
/// which is `field`.
fn parts(spec: &Spec, name: &str, field: &Field) -> Vec<Part> {
    let column = field.column(name);
    let part = |name: String, held, (rust, kept, value): (String, _, _)| Part {
        name,
        rust,
        kept,
        held,
        value,
    };
    let read = || {
        let plain = |rust: &str| (rust.to_owned(), "", "*value");
        match field.ty {
            Type::String => (
                "String".to_owned(),
                ".filter(|value| !value.contains('\\0'))",
                "value.clone()",
            ),
            Type::Decimal => ("Decimal".to_owned(), "", "value.clone()"),
            Type::Reference => (
                "u64".to_owned(),
                ".filter(|id| i64::try_from(*id).is_ok())",
                "*value",
            ),
            Type::Enum => plain(&entity::enum_name(spec, name)),
            Type::Int => plain("i32"),
            Type::Bigint => plain("i64"),
            Type::Date => plain("Date"),
            Type::Time => plain("Time"),
            _ => plain("bool"),
        }
    };
    if narrowing(field.ty) == Some(Narrowing::Range) {
        vec![
            part(format!("{column}_from"), "ge", read()),
            part(format!("{column}_to"), "le", read()),
        ]
    } else {
        vec![part(column, "eq", read())]
    }
}

/// `private`, as the start of a sentence on them.
fn are(private: &[Private]) -> String {
    let names: Vec<String> = private
        .iter()
        .map(|one| format!("`{}`", one.name))
        .collect();
    match names.as_slice() {
        [name] => format!("{name} is"),
        names => format!("{} are", names.join(", ")),
    }
}

/// The names `spec`'s fields have that are columns when a list names none.
fn shown(spec: &Spec) -> Vec<String> {
    let shown = spec.fields.iter().filter(|(name, field)| {
        spec.owner.as_ref() != Some(name) && !matches!(field.ty, Type::Text | Type::Json)
    });
    let mut shown: Vec<String> = shown.map(|(name, _)| name.clone()).collect();
    // A list needs a column: an entity whose fields are all long text shows
    // its first.
    if shown.is_empty() {
        let first = spec
            .fields
            .iter()
            .find(|(name, _)| spec.owner.as_ref() != Some(name));
        shown.extend(first.map(|(name, _)| name.clone()));
    }
    shown
}

impl List {
    /// The list of `columns`, narrowed by `filters`, that says nothing else.
    /// Its other columns are `read`: a search reads them, and a visitor may order
    /// it by them.
    pub(crate) fn of(columns: Vec<String>, filters: Vec<String>, read: Vec<String>) -> Self {
        Self {
            columns,
            search: Some(read.clone()),
            filters,
            sort: read,
            ..Self::default()
        }
    }

    /// The list `make:list`'s `arguments` describe, of one of `all`. With
    /// no `--column`, its columns are the ones the entity's crud lists.
    ///
    /// # Errors
    ///
    /// One line for an argument that is missing or not its form.
    pub(crate) fn from_arguments(
        arguments: &Arguments<'_>,
        all: &[Listed<'_>],
    ) -> Result<Self, Vec<String>> {
        let Some(entity) = arguments.entity else {
            return Err(vec![
                "a list is of an entity's rows; name it with `--entity <Entity>`".to_owned(),
            ]);
        };
        let per_page = match arguments.per_page.map(str::parse) {
            None => PER_PAGE,
            Some(Ok(count)) => count,
            Some(Err(_)) => return Err(vec!["`--per-page` is not a whole number".to_owned()]),
        };
        let mut columns = arguments.columns.clone();
        if let Some((_, spec)) = all
            .iter()
            .find(|(_, spec)| spec.name == entity)
            .filter(|_| columns.is_empty())
        {
            columns = shown(spec);
        }
        let search = &arguments.search;
        Ok(Self {
            entity: Some(entity.to_owned()),
            columns,
            search: (!search.is_empty()).then(|| search.clone()),
            filters: arguments.filters.clone(),
            sort: arguments.sort.clone(),
            totals: arguments.totals.clone(),
            order: arguments.order.unwrap_or(NEWEST).to_owned(),
            per_page,
        })
    }

    /// The field the rows are ordered by, and whether the largest is first;
    /// none when `order` is not its form.
    fn ordered(&self) -> Option<(&str, bool)> {
        match self.order.split_once(':') {
            None => Some((&self.order, false)),
            Some((field, "asc")) => Some((field, false)),
            Some((field, "desc")) => Some((field, true)),
            Some(_) => None,
        }
    }

    /// What in the list of a page is refused, given the app's entities `all`,
    /// one line each. `access` says who may open the page.
    pub(crate) fn problems(&self, access: &Access, all: &[Listed<'_>]) -> Vec<String> {
        let Some(entity) = &self.entity else {
            return vec!["its `[list]` has no `entity`, whose rows it lists".to_owned()];
        };
        let Some((path, spec)) = all.iter().find(|(_, spec)| spec.name == *entity) else {
            return vec![format!(
                "the app has no entity `{entity}`; `ignibyte make:entity {entity} …` makes one"
            )];
        };
        let mut out = Vec::new();
        if let Some(module) = module::of(path) {
            out.push(format!(
                "`{entity}` is the module `{module}`'s, and a module's tables are its own"
            ));
        }
        if *access == Access::Anyone && spec.owner.is_some() {
            out.push(format!(
                "the rows of `{entity}` are their owners', so `access` is `user`: not anyone may list them"
            ));
        }
        if *access == Access::Anyone {
            out.extend(self.unpublic(spec));
        } else if let Some(shared) = spec.access.as_ref()
            && !access.is_within(&shared.read)
        {
            out.push(format!(
                "`access` is {access}, and who may read `{entity}` is {}: the page would show its \
                 rows to others",
                shared.read
            ));
        }
        if self.columns.is_empty() {
            out.push("it has no column; name one with `--column <field>`".to_owned());
        }
        out.extend(self.refused(spec, all, access));
        let private = self.private(spec, access);
        if *access == Access::Anyone && !private.is_empty() {
            out.push(format!(
                "`access` is \"anyone\", and {} for some roles alone, which a signed-out visitor \
                 has none of",
                are(&private)
            ));
        }
        out
    }

    /// Why a list for anyone of `spec`'s rows would show what anyone may not
    /// see: it lists only what the entity's `[public]` names, of the rows it
    /// keeps, and is searched, narrowed, ordered and added up by no other field.
    fn unpublic(&self, spec: &Spec) -> Vec<String> {
        let name = &spec.name;
        let Some(public) = spec.public.as_ref() else {
            return vec![format!(
                "`access` is \"anyone\", and `{name}` has no `[public]` to say what of a row \
                 anyone may see"
            )];
        };
        let ordered = self.ordered().map(|(field, _)| field);
        let ordered = ordered.filter(|field| !matches!(*field, "created_at" | "updated_at"));
        let used = self
            .columns
            .iter()
            .chain(self.search.iter().flatten())
            .chain(&self.filters)
            .chain(&self.sort)
            .map(String::as_str)
            .chain(self.totals.iter().filter_map(|one| one.strip_prefix(SUM)))
            .chain(ordered);
        let mut out: Vec<String> = Vec::new();
        for field in used {
            let line = format!(
                "`access` is \"anyone\", and `{field}` is not in `{name}`'s `[public]`: a list \
                 for anyone uses only what anyone may see"
            );
            if !public.fields.iter().any(|one| one == field) && !out.contains(&line) {
                out.push(line);
            }
        }
        out
    }

    /// A line for each role that may see a field of its rows and is none of
    /// the app's `roles`.
    pub(crate) fn strangers(&self, all: &[Listed<'_>], roles: &[String]) -> Vec<String> {
        all.iter()
            .filter(|(_, spec)| self.entity.as_ref() == Some(&spec.name))
            .flat_map(|(path, spec)| crud::strangers(path, spec, roles))
            .collect()
    }

    /// What in the `[list]` of the entity `spec` is refused, one line each.
    pub(crate) fn own_problems(&self, spec: &Spec, all: &[Listed<'_>]) -> Vec<String> {
        let mut out = Vec::new();
        if self.entity.is_some() {
            out.push("its `[list]` names an `entity`, which is itself: take it out".to_owned());
        }
        out.extend(self.refused(spec, all, spec.readers()));
        out
    }

    /// The fields of `spec` this list has a use for that not all of `audience`
    /// may see.
    fn private(&self, spec: &Spec, audience: &Access) -> Vec<Private> {
        let sums = self.totals.iter().filter_map(|one| one.strip_prefix(SUM));
        let columns = if self.columns.is_empty() {
            shown(spec)
        } else {
            self.columns.clone()
        };
        let mut named: Vec<String> = columns
            .iter()
            .chain(&self.filters)
            .map(String::as_str)
            .chain(sums)
            .flat_map(|name| {
                let column = spec.field(name).map(|field| field.column(name));
                column.into_iter().chain([name.to_owned()])
            })
            .collect();
        named.dedup();
        let mut out = crud::private(spec, audience);
        out.retain(|one| named.contains(&one.name));
        out
    }

    /// What is refused of a list of `spec`'s rows, which `audience` opens,
    /// wherever it is.
    fn refused(&self, spec: &Spec, all: &[Listed<'_>], audience: &Access) -> Vec<String> {
        let mut out = Vec::new();
        // The rows are everyone's, and what each refers to is sent with it.
        if spec.owner.is_none() {
            for name in self.columns.iter().chain(&self.filters) {
                let reference = spec
                    .field(name)
                    .and_then(|field| crud::reference(name, field, all))
                    .filter(|reference| reference.owner.is_some());
                out.extend(reference.map(|reference| {
                    format!(
                        "the column or filter `{name}` is a `{}`, whose rows are their owners', and \
                         the rows of `{}` are listed for everyone",
                        reference.model, spec.name
                    )
                }));
            }
        }
        out.extend(self.misfits(spec, all));
        let private = crud::private(spec, audience);
        let is_private = |name: &str| private.iter().any(|one| one.name == name);
        for name in self.search.iter().flatten().filter(|name| is_private(name)) {
            out.push(format!(
                "the searched field `{name}` is for some roles alone, and what a search finds would \
                 tell the others of it"
            ));
        }
        if let Some((name, _)) = self.ordered().filter(|(name, _)| is_private(name)) {
            out.push(format!(
                "the rows are in the order of `{name}`, which is for some roles alone: their places \
                 would tell the others of it"
            ));
        }
        let mut asked: Vec<String> = ASKED.map(str::to_owned).to_vec();
        for name in &self.filters {
            let Some(field) = spec.field(name) else {
                continue;
            };
            for part in parts(spec, name, field) {
                if asked.contains(&part.name) {
                    out.push(format!(
                        "the filter `{name}` is `{}` in the address, which the list has already",
                        part.name
                    ));
                }
                asked.push(part.name);
            }
        }
        let sortable = |name: &str| {
            matches!(name, "created_at" | "updated_at")
                || spec.field(name).is_some_and(|field| is_ordered(field.ty))
        };
        if !self.ordered().is_some_and(|(name, _)| sortable(name)) {
            out.push(format!(
                "the order `{}` is not one: `<field>` or `<field>:desc`, of `created_at`, \
                 `updated_at` or a field that is no `text`, `json` or `reference`",
                self.order
            ));
        }
        if !(1..=MOST).contains(&self.per_page) {
            out.push(format!(
                "`per_page` is {}, and a page has 1 to {MOST} rows",
                self.per_page
            ));
        }
        out
    }

    /// A line for each field the list names that is none of `spec`'s, is named
    /// twice in one part, or does not fit that part.
    fn misfits(&self, spec: &Spec, all: &[Listed<'_>]) -> Vec<String> {
        let mut out = Vec::new();
        let mut judge =
            |part: &str, names: &[String], refused: &dyn Fn(&str, &Field) -> Option<String>| {
                for (nth, name) in names.iter().enumerate() {
                    let problem = match spec.field(name) {
                        None => Some(format!("is no field of `{}`", spec.name)),
                        Some(_) if names.iter().take(nth).any(|earlier| earlier == name) => {
                            Some("is given twice".to_owned())
                        }
                        Some(field) => refused(name, field),
                    };
                    out.extend(problem.map(|problem| format!("the {part} `{name}` {problem}")));
                }
            };
        let nameless = |name: &str, field: &Field| {
            (field.ty == Type::Reference && crud::reference(name, field, all).is_none()).then(
                || {
                    "is a `reference` to a model that is no entity, or that has no required \
                 `string` field to name a row by"
                        .to_owned()
                },
            )
        };
        judge("column", &self.columns, &|name, field| match field.ty {
            Type::Json => Some("is a `json`, which a column cannot show".to_owned()),
            Type::File | Type::Files => Some(format!(
                "is a `{}`, whose files are shown on the row's own page",
                field.ty.name()
            )),
            _ => nameless(name, field),
        });
        judge(
            "searched field",
            self.search.as_deref().unwrap_or_default(),
            &|_, field| {
                (!matches!(field.ty, Type::String | Type::Text)).then(|| {
                    format!(
                        "is a `{}`; a search reads a `string` or a `text`",
                        field.ty.name()
                    )
                })
            },
        );
        judge("filter", &self.filters, &|name, field| {
            if narrowing(field.ty).is_some() {
                return nameless(name, field);
            }
            Some(format!(
                "is a `{}`; a filter is an `enum`, a `bool`, a `string`, a `reference`, a number or \
                 a `date`",
                field.ty.name()
            ))
        });
        let columns = if self.columns.is_empty() {
            shown(spec)
        } else {
            self.columns.clone()
        };
        judge("sort", &self.sort, &|name, field| {
            if !is_ordered(field.ty) {
                Some(format!("is a `{}`, which has no order", field.ty.name()))
            } else if columns.iter().any(|column| column == name) {
                None
            } else {
                Some("is no column, and a visitor sorts by a column's header".to_owned())
            }
        });
        let totals = self.totals.iter().filter(|total| *total != COUNT);
        let sums: Vec<String> = totals
            .map(|total| total.strip_prefix(SUM).unwrap_or(total).to_owned())
            .collect();
        judge("total", &sums, &|name, field| {
            if !self.totals.contains(&format!("{SUM}{name}")) {
                Some(format!("is no total: `{COUNT}`, or `{SUM}<field>`"))
            } else if summed(field.ty).is_none() {
                Some(format!("is a `{}`, which is not added up", field.ty.name()))
            } else {
                None
            }
        });
        out
    }

    /// The text of the table, which a spec names `table`, as a command writes
    /// it.
    pub(crate) fn text(&self, table: &str) -> String {
        let mut out = format!("\n[{table}]\n");
        if let Some(entity) = &self.entity {
            out.push_str(&format!("entity = {}\n", entity::quote(entity)));
        }
        let array = |key: &str, all: &[String]| {
            if all.is_empty() {
                String::new()
            } else {
                entity::array(key, all)
            }
        };
        out.push_str(&array("columns", &self.columns));
        if let Some(search) = &self.search {
            out.push_str(&entity::array("search", search));
        }
        for (key, all) in [
            ("filters", &self.filters),
            ("sort", &self.sort),
            ("totals", &self.totals),
        ] {
            out.push_str(&array(key, all));
        }
        out.push_str(&format!(
            "order = {}\nper_page = {}\n",
            entity::quote(&self.order),
            self.per_page
        ));
        out
    }

    /// What the templates are given of the list of `spec`'s rows, whose page is
    /// for `audience`; none when a field it names is none of them.
    pub(crate) fn half(&self, spec: &Spec, all: &[Listed<'_>], audience: &Access) -> Option<Half> {
        let hidden = crud::private(spec, audience);
        // A list for anyone shows and searches what the entity's `[public]` names alone.
        let public = spec.public.as_ref().filter(|_| *audience == Access::Anyone);
        let seen =
            |name: &str| public.is_none_or(|one| one.fields.iter().any(|field| field == name));
        let (by, descending) = self.ordered()?;
        let columns = if self.columns.is_empty() {
            shown(spec)
        } else {
            self.columns.clone()
        };
        let mut related = Vec::new();
        let mut inputs = Vec::new();
        for name in &columns {
            let field = spec.field(name)?;
            let reference = crud::reference(name, field, all);
            inputs.push(crud::input(spec, name, field, reference.as_ref()));
            related.extend(reference);
        }
        let mut filters = Vec::new();
        for name in &self.filters {
            let field = spec.field(name)?;
            let chosen = crud::reference(name, field, all);
            filters.push(Filter {
                input: crud::input(spec, name, field, chosen.as_ref()),
                parts: parts(spec, name, field),
                worded: field.ty == Type::String,
                chosen,
            });
        }
        let mut sums = Vec::new();
        for name in self.totals.iter().filter_map(|one| one.strip_prefix(SUM)) {
            let field = spec.field(name)?;
            sums.push(Sum {
                input: crud::input(spec, name, field, None),
                summed: summed(field.ty)?,
            });
        }
        let text = |field: &Field| matches!(field.ty, Type::String | Type::Text);
        let searched: Vec<String> = match &self.search {
            Some(search) => search.clone(),
            None => spec
                .fields
                .iter()
                .filter(|(name, field)| {
                    text(field) && seen(name) && !hidden.iter().any(|one| one.name == *name)
                })
                .map(|(name, _)| name.clone())
                .collect(),
        };
        let searched: Vec<String> = searched
            .iter()
            .map(|name| format!("{}::{name}.contains(&term)", spec.name))
            .collect();
        let hides = inputs
            .iter()
            .any(|input| hidden.iter().any(|one| one.name == input.name));
        Some(Half {
            model: spec.name.clone(),
            owned: spec.owner.as_ref().map(|owner| format!("{owner}_id")),
            public: public.and_then(|one| one.filter(spec)),
            kept: public.and_then(|one| one.kind(spec)),
            searched: (!searched.is_empty()).then(|| searched.join(" | ")),
            hides,
            columns: inputs,
            related,
            private: self.private(spec, audience),
            filters,
            sorts: self.sort.clone(),
            sums,
            counted: self.totals.iter().any(|total| total == COUNT),
            by: by.to_owned(),
            descending,
            per_page: self.per_page,
        })
    }

    /// What the templates are given for the list of `page`; none when its
    /// entity is not one of `all`. `access` says who may open the page.
    pub(crate) fn view<'page>(
        &self,
        page: &'page Page,
        access: &Access,
        all: &[Listed<'_>],
    ) -> Option<View<'page>> {
        let entity = self.entity.as_ref()?;
        let (_, spec) = all.iter().find(|(_, spec)| spec.name == *entity)?;
        self.view_of(page, spec, self.half(spec, all, access)?)
    }

    /// What the templates are given for `half`, the list of `spec`'s rows on
    /// `page`; none when a column is no field of `spec`.
    pub(crate) fn view_of<'page>(
        &self,
        page: &'page Page,
        spec: &Spec,
        half: Half,
    ) -> Option<View<'page>> {
        let mut uses = vec![
            "use laravel::pagination::Paginator;".to_owned(),
            "use serde::Serialize;".to_owned(),
        ];
        uses.extend(half.uses());
        for name in &self.columns {
            uses.extend(crud::used(spec.field(name)?.ty).map(str::to_owned));
        }
        uses.sort();
        uses.dedup();
        let mut models = half.models();
        models.push(spec.name.clone());
        for name in &self.columns {
            if spec.field(name)?.ty == Type::Enum {
                models.push(entity::enum_name(spec, name));
            }
        }
        if spec.owner.is_some() || !half.private.is_empty() {
            models.push("User".to_owned());
        }
        models.extend(half.kept.clone());
        models.sort();
        models.dedup();
        let units = half.inputs().any(Input::is_number);
        Some(View {
            page,
            fields: half.constants(),
            units,
            roles: false,
            list: half,
            asked: "Asked",
            user: "User",
            shared: false,
            uses,
            models: match models.as_slice() {
                [model] => model.clone(),
                models => format!("{{{}}}", models.join(", ")),
            },
        })
    }
}

impl View<'_> {
    /// It with a user's role as one of the app's ([`Half::naming_roles`]).
    pub(crate) fn naming_roles(self) -> Self {
        let list = self.list.naming_roles();
        let roles = list.inputs().any(|input| input.name == members::ROLE);
        Self {
            roles,
            fields: list.constants(),
            list,
            ..self
        }
    }

    /// Adds the `use` lines `more` of what a template has beside the list.
    pub(crate) fn add_uses(&mut self, more: &[&str]) {
        self.uses.extend(more.iter().map(|line| (*line).to_owned()));
        self.uses.sort();
        self.uses.dedup();
    }
}

impl Half {
    /// Every field it names: its columns, what it is narrowed by and its sums.
    fn inputs(&self) -> impl Iterator<Item = &Input> {
        let filters = self.filters.iter().map(|filter| &filter.input);
        let sums = self.sums.iter().map(|sum| &sum.input);
        self.columns.iter().chain(filters).chain(sums)
    }

    /// The constant of each of them, once.
    fn constants(&self) -> Vec<Constant> {
        let mut out: Vec<Constant> = Vec::new();
        for input in self.inputs() {
            let one = Constant {
                constant: input.constant.clone(),
                said: input.said.clone(),
            };
            if !out.contains(&one) {
                out.push(one);
            }
        }
        out
    }

    /// It with a user's role as one of the app's, which is stored as a text:
    /// its choices are the roles there are, and not those the users have.
    fn naming_roles(mut self) -> Self {
        for column in self
            .columns
            .iter_mut()
            .filter(|one| one.name == members::ROLE)
        {
            column.name_roles();
        }
        for filter in &mut self.filters {
            if filter.input.name == members::ROLE {
                filter.input.name_roles();
                filter.worded = false;
            }
        }
        self
    }

    /// The names of its columns, in its order.
    pub(crate) fn columns(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().map(|column| column.name.as_str())
    }

    /// The `use` lines of other crates that what it adds to its columns needs.
    pub(crate) fn uses(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.related.is_empty() {
            out.push(crud::JSON.to_owned());
        }
        let parts = self.filters.iter().flat_map(|filter| &filter.parts);
        let types = parts
            .map(|part| part.rust.as_str())
            .chain(self.sums.iter().map(|sum| sum.summed));
        for rust in types {
            match rust {
                "Decimal" => out.extend(crud::used(Type::Decimal).map(str::to_owned)),
                "Time" => out.extend(crud::used(Type::Time).map(str::to_owned)),
                "Date" => out.extend(crud::used(Type::Date).map(str::to_owned)),
                _ => {}
            }
        }
        out
    }

    /// The models it names beside the entity's own.
    pub(crate) fn models(&self) -> Vec<String> {
        let chosen = self
            .filters
            .iter()
            .filter_map(|filter| filter.chosen.as_ref());
        let mut out: Vec<String> = chosen.map(|reference| reference.model.clone()).collect();
        for filter in &self.filters {
            let parts = filter
                .parts
                .iter()
                .filter(|_| filter.input.ty == Type::Enum.name());
            out.extend(parts.map(|part| part.rust.clone()));
        }
        out
    }
}
