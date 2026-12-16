//! The `list` recipe: `ignibyte make:list <Name> --entity <Entity>` gives
//! the app a page that lists an entity's rows, beside its crud or with
//! none. The list is the `[list]` table of the page's spec, so its path,
//! its link and who may open it are the page's. The query and the field
//! list are generated; the handler and the React page are seams.

use serde::{Deserialize, Serialize};

use crate::crud::{self, Input, Listed, Reference};
use crate::entity::{self, Field, Spec, Type};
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
const ASKED: [&str; 2] = ["search", "page"];

/// The `[list]` table of a page's spec.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct List {
    /// The entity whose rows it lists.
    entity: String,
    /// The fields that are its columns, in order.
    columns: Vec<String>,
    /// The fields a visitor may narrow it by.
    #[serde(default)]
    filters: Vec<String>,
    /// The field it is ordered by, and `:desc` for the largest first.
    order: String,
    /// The rows on one page.
    per_page: u32,
}

/// What `make:list` was given beside a page's own arguments.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// `--entity`.
    pub(crate) entity: Option<&'given str>,
    /// Each `--column`.
    pub(crate) columns: Vec<String>,
    /// Each `--filter`.
    pub(crate) filters: Vec<String>,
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
    /// The entity's model: `Task`.
    model: String,
    /// The file of the model's TypeScript type: `task`.
    row: String,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The models the Rust file names, as a `use` list.
    models: String,
    /// The column naming a row's owner, whose rows alone are listed; none
    /// when every row is.
    owner: Option<String>,
    /// The path a row's page is under; none when the entity has no crud.
    item: Option<String>,
    /// The condition a search adds; none when no field is text.
    searched: Option<String>,
    /// The columns.
    columns: Vec<Input>,
    /// The filters.
    filters: Vec<Input>,
    /// The references among the columns.
    references: Vec<Reference>,
    /// The column the rows are ordered by.
    by: String,
    /// `asc` or `desc`.
    direction: &'static str,
    /// The rows on one page.
    per_page: u32,
}

impl List {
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
            let shown = spec.fields.iter().filter(|(name, field)| {
                spec.owner.as_ref() != Some(name) && !matches!(field.ty, Type::Text | Type::Json)
            });
            columns = shown.map(|(name, _)| name.clone()).collect();
        }
        Ok(Self {
            entity: entity.to_owned(),
            columns,
            filters: arguments.filters.clone(),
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

    /// What in the list is refused, given the app's entities `all`, one line
    /// each. `access` says who may open the page.
    pub(crate) fn problems(&self, access: &Access, all: &[Listed<'_>]) -> Vec<String> {
        let Some((path, spec)) = all.iter().find(|(_, spec)| spec.name == self.entity) else {
            return vec![format!(
                "the app has no entity `{}`; `ignibyte make:entity {} …` makes one",
                self.entity, self.entity
            )];
        };
        let mut out = Vec::new();
        // The rows are everyone's, and what each refers to is sent with it.
        if spec.owner.is_none() {
            for name in &self.columns {
                let reference = spec
                    .field(name)
                    .and_then(|field| crud::reference(name, field, all))
                    .filter(|reference| reference.owner.is_some());
                out.extend(reference.map(|reference| {
                    format!(
                        "the column `{name}` is a `{}`, whose rows are their owners', and the \
                         rows of `{}` are listed for everyone",
                        reference.model, self.entity
                    )
                }));
            }
        }
        if let Some(module) = module::of(path) {
            out.push(format!(
                "`{}` is the module `{module}`'s, and a module's tables are its own",
                self.entity
            ));
        }
        if *access == Access::Anyone && spec.owner.is_some() {
            out.push(format!(
                "the rows of `{}` are their owners', so `access` is `user`: not anyone may list them",
                self.entity
            ));
        }
        if let Some(shared) = spec.access.as_ref()
            && !access.is_within(&shared.read)
        {
            out.push(format!(
                "`access` is {access}, and who may read `{}` is {}: the page would show its \
                 rows to others",
                self.entity, shared.read
            ));
        }
        if self.columns.is_empty() {
            out.push("it has no column; name one with `--column <field>`".to_owned());
        }
        let mut judge =
            |part: &str, names: &[String], refused: &dyn Fn(&str, &Field) -> Option<String>| {
                for (nth, name) in names.iter().enumerate() {
                    let problem = match spec.field(name) {
                        None => Some(format!("is no field of `{}`", self.entity)),
                        Some(_) if names.iter().take(nth).any(|earlier| earlier == name) => {
                            Some("is given twice".to_owned())
                        }
                        Some(field) => refused(name, field),
                    };
                    out.extend(problem.map(|problem| format!("the {part} `{name}` {problem}")));
                }
            };
        judge("column", &self.columns, &|name, field| match field.ty {
            Type::Json => Some("is a `json`, which a column cannot show".to_owned()),
            Type::Reference if crud::reference(name, field, all).is_none() => Some(
                "is a `reference` to a model that is no entity, or that has no required \
                 `string` field to name a row by"
                    .to_owned(),
            ),
            _ => None,
        });
        judge("filter", &self.filters, &|name, field| {
            if ASKED.contains(&name) {
                Some("has a name the list's own query string has".to_owned())
            } else if matches!(field.ty, Type::Enum | Type::Bool) {
                None
            } else {
                Some(format!(
                    "is a `{}`; a filter is an `enum` or a `bool`",
                    field.ty.name()
                ))
            }
        });
        let sortable = |name: &str| {
            matches!(name, "created_at" | "updated_at")
                || spec.field(name).is_some_and(|field| {
                    !matches!(field.ty, Type::Text | Type::Json | Type::Reference)
                })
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

    /// The table's text, as `make:list` writes it.
    pub(crate) fn text(&self) -> String {
        format!(
            "\n[list]\nentity = {}\n{}{}order = {}\nper_page = {}\n",
            entity::quote(&self.entity),
            entity::array("columns", &self.columns),
            entity::array("filters", &self.filters),
            entity::quote(&self.order),
            self.per_page
        )
    }

    /// What the templates are given for the list of `page`; none when its
    /// entity is not one of `all`. `cruds` are the entities with a crud.
    pub(crate) fn view<'page>(
        &self,
        page: &'page Page,
        all: &[Listed<'_>],
        cruds: &[Listed<'_>],
    ) -> Option<View<'page>> {
        let (_, spec) = all.iter().find(|(_, spec)| spec.name == self.entity)?;
        let (by, descending) = self.ordered()?;
        let mut references = Vec::new();
        let mut columns = Vec::new();
        let mut models = vec![spec.name.clone()];
        let mut uses = vec![
            "use laravel::pagination::Paginator;".to_owned(),
            "use serde::Serialize;".to_owned(),
        ];
        for name in &self.columns {
            let field = spec.field(name)?;
            uses.extend(crud::used(field.ty).map(str::to_owned));
            if field.ty == Type::Enum {
                models.push(entity::enum_name(spec, name));
            }
            references.extend(crud::reference(name, field, all));
            let mut column = crud::input(spec, name, field, references.last());
            column.list = true;
            columns.push(column);
        }
        if !references.is_empty() {
            uses.push(crud::JSON.to_owned());
        }
        uses.sort();
        uses.dedup();
        let mut filters = Vec::new();
        if spec.owner.is_some() {
            models.push("User".to_owned());
        }
        for name in &self.filters {
            let field = spec.field(name)?;
            if field.ty == Type::Enum {
                models.push(entity::enum_name(spec, name));
            }
            let mut filter = crud::input(spec, name, field, None);
            filter.rust = filter_type(spec, name, field);
            filters.push(filter);
        }
        models.sort();
        models.dedup();
        let searched: Vec<String> = spec
            .fields
            .iter()
            .filter(|(_, field)| matches!(field.ty, Type::String | Type::Text))
            .map(|(name, _)| format!("{}::{name}.contains(&term)", spec.name))
            .collect();
        Some(View {
            page,
            model: spec.name.clone(),
            row: spec.file(),
            uses,
            models: match models.as_slice() {
                [model] => model.clone(),
                models => format!("{{{}}}", models.join(", ")),
            },
            owner: spec.owner.as_ref().map(|owner| format!("{owner}_id")),
            item: cruds
                .iter()
                .any(|(_, with)| with.name == spec.name)
                .then(|| format!("/{}", spec.table)),
            searched: (!searched.is_empty()).then(|| searched.join(" | ")),
            columns,
            filters,
            references,
            by: by.to_owned(),
            direction: if descending { "desc" } else { "asc" },
            per_page: self.per_page,
        })
    }
}

/// The Rust type a filter by the field `name` of `spec` reads.
fn filter_type(spec: &Spec, name: &str, field: &Field) -> String {
    if field.ty == Type::Enum {
        entity::enum_name(spec, name)
    } else {
        "bool".to_owned()
    }
}
