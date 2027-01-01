//! The `action` recipe: one write over several entities, such as a sale. Its
//! spec, in `actions/`, says what it asks for, who may run it, and the rows it is
//! given. The recipe writes its form or its button, its routes, the locks and the
//! transaction; its body is the app's, and is all that is written by hand.

mod does;

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::catalog::Kind;
use crate::compose;
use crate::compose::Library;
use crate::compose::Target;
use crate::crud;
use crate::crud::Input;
use crate::crud::Listed;
use crate::crud::Reference;
use crate::crud::Unique;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::entity::Drops;
use crate::entity::Enumeration;
use crate::entity::Field;
use crate::entity::Needs;
use crate::entity::Type;
use crate::error::Error;
use crate::frame::Framed;
use crate::library;
use crate::members;
use crate::module;
use crate::outputs;
use crate::page;
use crate::part;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::role;
use crate::role::Access;
use crate::rules;
use crate::shell;
use crate::surface::Item;
use crate::surface::Served;
use crate::written;

/// The folder of the specs.
const FOLDER: &str = "actions";

/// The model of a user, which is no entity of the app's.
const USER: &str = "User";

/// The field of a user that `[only.<field>]` holds a member of the staff by.
const ROLE: &str = "role";

/// What a spec's file name ends in.
const SUFFIX: &str = ".action.toml";

/// The output whose file says the app has had an action.
const MARK: &str = "module";

/// The names that are the recipe's own files, or a page of a crud's.
const KEPT: [&str; 4] = ["Half", "Mod", "Posts", "Edit"];

/// What its form posts, or its body is given, under a name of its own.
const RESERVED: [&str; 5] = ["once", "id", "user", "input", "rows"];

/// An action of the app.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Action {
    /// The action, in Pascal case.
    name: String,
    /// One line saying what it does.
    about: String,
    /// What its button says.
    label: String,
    /// The entity whose row it is done to.
    on: Option<String>,
    /// The path of one that is on no row.
    path: Option<String>,
    /// Who may run it.
    access: Access,
    /// The entities whose rows it writes.
    writes: Vec<String>,
    /// Whether it takes something away.
    #[serde(default)]
    is_destructive: bool,
    /// The rows it is for, of those it may be on.
    when: Option<When>,
    /// What its form asks for.
    #[serde(default, deserialize_with = "entity::fields")]
    fields: Vec<(String, Field)>,
    /// The same as `when`, of the rows a reference may be set to. A member of the
    /// staff is held by `role`, to roles of the app.
    #[serde(default)]
    only: BTreeMap<String, When>,
    /// What its post says when it is done; "Done." when the spec says nothing.
    done: Option<String>,
    /// The rows a user may run it on: those a field names them in.
    mine: Option<Mine>,
    /// The fields of the row it is on that it sets, and to what; its body is
    /// then generated.
    #[serde(default)]
    sets: BTreeMap<String, toml::Value>,
    /// The optional fields of the row it sets to none.
    #[serde(default)]
    clears: Vec<String>,
    /// Whether it deletes the row.
    #[serde(default)]
    deletes: bool,
}

/// The rows of the entity an action is on that a user may run it on: those whose
/// `field` names them, or any, for a role of `any`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Mine {
    /// The field of the row, a `reference` to `User`.
    field: String,
    /// The roles that may run it on any row.
    #[serde(default)]
    any: Vec<String>,
    /// Why another's row will not do, as a sentence.
    says: String,
}

/// What the templates are given of [`Mine`].
#[derive(Clone, Debug, Serialize)]
struct Theirs {
    /// Whether `row` is one the field names `user` in, as Rust.
    names: String,
    /// The roles that may run it on any row, as a Rust slice.
    any: String,
    /// Why another's row will not do, as a Rust string.
    says: String,
}

/// The rows a thing is for: those whose field has one of these values.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct When {
    /// The field, an `enum`.
    field: String,
    /// The values.
    is: Vec<String>,
    /// Why another row will not do, as a sentence.
    says: String,
}

/// What `ignibyte make:action` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The action, in Pascal case.
    pub(crate) name: &'given str,
    /// What it does.
    pub(crate) about: &'given str,
    /// `--on`.
    pub(crate) on: Option<&'given str>,
    /// `--path`.
    pub(crate) path: Option<&'given str>,
    /// `--label`; the name in words when left out.
    pub(crate) label: Option<&'given str>,
    /// `--access`; a signed-in user when left out.
    pub(crate) access: Option<&'given str>,
    /// `--done`; "Done." when left out.
    pub(crate) done: Option<&'given str>,
    /// Each `--write`.
    pub(crate) writes: Vec<String>,
    /// Each `--field`.
    pub(crate) fields: Vec<String>,
    /// Each `--sets <field>=<value>`.
    pub(crate) sets: Vec<String>,
    /// Each `--clears <field>`.
    pub(crate) clears: Vec<String>,
    /// `--deletes`.
    pub(crate) deletes: bool,
    /// The version of the first one's migration.
    pub(crate) at: Option<&'given str>,
}

/// What the templates are given of the rows a thing is for.
#[derive(Clone, Debug, Serialize)]
struct Fit {
    /// The field: `status`.
    field: String,
    /// What `matches!` takes to say that `row` is one.
    kept: String,
    /// The values, as the items of a Rust slice.
    values: String,
    /// Why another will not do, as a Rust string.
    says: String,
}

/// What the templates are given of the roles a member of the staff is held to.
#[derive(Clone, Debug, Serialize)]
struct Named {
    /// The constant of the half that names them: `TO_ROLES`.
    constant: String,
    /// The roles, as a Rust slice.
    roles: String,
    /// Why a member of another role will not do, as a Rust string.
    says: String,
}

/// What the templates are given of a row the body is given.
#[derive(Clone, Debug, Serialize)]
struct Row {
    /// What it is called: `vehicle`.
    name: String,
    /// Its model.
    model: String,
    /// The column of the form that names it; none for the row the action is on.
    column: Option<String>,
    /// The column naming its owner, when it must be the user's.
    owner: Option<String>,
    /// The field that names it in a form; empty for the row the action is on.
    shows: String,
    /// Whether the form may leave it out.
    optional: bool,
    /// It, inside a sentence.
    lower: String,
    /// Whether the action may write it.
    written: bool,
    /// The rows that will do.
    when: Option<Fit>,
    /// Whether it is a member of the staff: a user with a role of the app.
    members: bool,
    /// The roles such a member is held to; none when any role will do.
    named: Option<Named>,
    /// The rows of it a user may run the action on; only the row it is on.
    mine: Option<Theirs>,
    /// The filter that keeps the rows anyone may see, as Rust, for one that is
    /// for anyone: only the row it is on.
    public: Option<String>,
}

/// What the templates are given of the entity an action is on.
#[derive(Clone, Debug, Serialize)]
struct On {
    /// Its model: `Vehicle`.
    model: String,
    /// The module of its crud: `vehicle`.
    file: String,
    /// Its table.
    table: String,
    /// The rows the action is for.
    when: Option<Fit>,
    /// The rows a user may run it on.
    mine: Option<Theirs>,
    /// The module, under `src/rows/`, of the row's page for anyone, which the
    /// form shows the row as, for one that is for anyone.
    public: Option<String>,
}

/// What the templates are given of one action.
#[derive(Clone, Debug, Serialize)]
struct View {
    /// The name: `RecordSale`.
    name: String,
    /// The name in snake case: `record_sale`.
    file: String,
    /// The name in kebab case: `record-sale`.
    kebab: String,
    /// What it does, as a sentence.
    about: String,
    /// What its button says, as a string of Rust and of TOML.
    title: String,
    /// What its post says when it is done, as a string of Rust.
    done: String,
    /// When the page of a row offers it, as Rust of `user` and `row` that a
    /// method may be called on; none when it always does.
    offered_if: Option<String>,
    /// The spec's path.
    spec: String,
    /// The page of its form, as `pages.actions.record-sale`.
    page: String,
    /// The path of its routes.
    path: String,
    /// The same, as `format!` takes it with the row's id.
    offered: String,
    /// The same, as the page of its form posts to it.
    action: String,
    /// Where its form's "Cancel" leads; none for one that is on no row.
    cancel: Option<String>,
    /// Whether it is for a signed-in user.
    signed: bool,
    /// The roles it is for, as a Rust slice; none when it is for more.
    roles: Option<String>,
    /// Whether it has a page with a form.
    form: bool,
    /// Whether it takes something away.
    is_destructive: bool,
    /// The entity it is on.
    on: Option<On>,
    /// The fields of its form.
    fields: Vec<Input>,
    /// The first of them, as an example; empty when there is none.
    first: String,
    /// Where its body's example refuses: that field, or the action.
    refusal: String,
    /// What its fields' own module uses, as the items of a `use` list.
    said: &'static str,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The models its half names, as the items of a `use` list.
    models: String,
    /// The enums the fields need.
    enums: Vec<Enumeration>,
    /// What the rules of its fields need beside Laravel's.
    needs: Needs,
    /// The rows the body is given: the one it is on, then the form's.
    rows: Vec<Row>,
    /// The same, in the order they are locked.
    locks: Vec<Row>,
    /// Those of them the form chooses.
    chosen: Vec<Row>,
    /// The unique indexes of what it writes.
    uniques: Vec<Unique>,
    /// The column of a turned-off member, in an app whose members may be
    /// turned off: a member of the staff it takes is then an active one.
    off: Option<&'static str>,
    /// Its body, when its spec says what it does to the row it is on.
    does: Option<does::Body>,
}

/// The actions on the rows of one entity.
#[derive(Debug, Serialize)]
struct Acted {
    /// The table.
    table: String,
    /// The model.
    model: String,
    /// Whether one of them is for some roles.
    roled: bool,
    /// Whether what it offers depends on who asks: one is for some roles, or for
    /// the rows a field names the user in.
    asks: bool,
    /// The actions.
    actions: Vec<View>,
}

/// The row's page for anyone that an action for anyone is under.
#[derive(Clone, Debug)]
struct Opened {
    /// Its path before the row's id: `/cars`.
    under: String,
    /// Its module under `src/rows/`: `car`.
    file: String,
}

/// What the template that declares every action is given.
#[derive(Debug, Serialize)]
struct Listing {
    /// The actions, in their files' order.
    actions: Vec<View>,
    /// Whether one is for a signed-in user.
    signed: bool,
    /// Whether one is for some roles.
    only: bool,
    /// Whether one on a row is.
    roled: bool,
    /// The entities with an action on their rows, for a signed-in user.
    acted: Vec<Acted>,
    /// The same, of actions for anyone, which a row's page for anyone offers.
    publicly: Vec<Acted>,
    /// Their models, as the items of a `use` list.
    models: String,
}

impl When {
    /// Why it says nothing of the rows of `spec`, which `what` is of, one line
    /// each.
    fn problems(&self, what: &str, spec: &entity::Spec) -> Vec<String> {
        let name = &self.field;
        let mut out = Vec::new();
        match spec.field(name) {
            Some(field) if field.ty == Type::Enum && !field.optional => {
                let values = field.values.as_deref().unwrap_or_default();
                if self.is.is_empty() {
                    out.push(format!("{what} has no value in `is`"));
                }
                let unknown = self.is.iter().filter(|value| !values.contains(value));
                out.extend(unknown.map(|value| {
                    format!(
                        "{what} is `{name} = {value}`, which is none of the `values` of `{}`",
                        spec.name
                    )
                }));
            }
            _ => out.push(format!(
                "{what} is by `{name}`, which is no required `enum` of `{}`",
                spec.name
            )),
        }
        out.extend(self.unsaid(what));
        out
    }

    /// Why it, which `what` is of, does not tell a visitor what is wrong; none
    /// when it does.
    fn unsaid(&self, what: &str) -> Option<String> {
        let is_silent = self.says.trim().is_empty() || self.says.chars().any(char::is_control);
        is_silent.then(|| {
            format!("{what} does not say in `says`, on one line, why another row will not do")
        })
    }

    /// Why it, which `what` is of, cannot hold a member of the staff to roles, in
    /// an app with the `roles`, one line each.
    fn role_problems(&self, what: &str, roles: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        if self.field != ROLE {
            out.push(format!(
                "`{what}` is by `{}`, and a member of the staff is held by `{ROLE}` alone",
                self.field
            ));
        } else if self.is.is_empty() {
            out.push(format!("`{what}` has no role in `is`"));
        } else {
            out.extend(Access::Roles(self.is.clone()).problems(what, roles));
        }
        out.extend(self.unsaid(&format!("`{what}`")));
        out
    }

    /// What the templates are given of it, when it holds the member of the staff
    /// the field `name` asks for.
    fn named(&self, name: &str) -> Named {
        Named {
            constant: format!("{}_ROLES", name.to_uppercase()),
            roles: Access::Roles(self.is.clone()).rust().unwrap_or_default(),
            says: entity::quote(&self.says),
        }
    }

    /// What the templates are given of it, when it is of the rows of `spec`.
    fn fit(&self, spec: &entity::Spec) -> Fit {
        let ty = entity::enum_name(spec, &self.field);
        let values: Vec<String> = self
            .is
            .iter()
            .map(|value| format!("{ty}::{}", rules::pascal(value)))
            .collect();
        Fit {
            kept: format!("row.{}, {}", self.field, values.join(" | ")),
            values: values.join(", "),
            says: entity::quote(&self.says),
            field: self.field.clone(),
        }
    }

    /// Its table in a spec, under `at`.
    fn text(&self, at: &str) -> String {
        format!(
            "\n[{at}]\nfield = {}\nis = {}\nsays = {}\n",
            entity::quote(&self.field),
            entity::list(&self.is),
            entity::quote(&self.says)
        )
    }
}

impl Mine {
    /// Why it says nothing of the rows of `spec`, in an app with the `roles`, one
    /// line each.
    fn problems(&self, spec: &entity::Spec, roles: &[String]) -> Vec<String> {
        let name = &self.field;
        let mut out = Vec::new();
        let names_user = spec
            .field(name)
            .is_some_and(|field| field.ty == Type::Reference && field.to.as_deref() == Some(USER));
        if !names_user {
            out.push(format!(
                "`[mine]` is by `{name}`, which is no `reference` to `User` of `{}`",
                spec.name
            ));
        }
        for role in self.any.iter().filter(|role| !roles.contains(role)) {
            out.push(format!(
                "`[mine]` names `{role}` in `any`, which is no role of the app"
            ));
        }
        if self.says.trim().is_empty() || self.says.chars().any(char::is_control) {
            out.push(
                "`[mine]` does not say in `says`, on one line, why another's row will not do"
                    .to_owned(),
            );
        }
        out
    }

    /// What the templates are given of it, when it is of the rows of `spec`.
    fn theirs(&self, spec: &entity::Spec) -> Theirs {
        let field = spec.field(&self.field);
        let column = field.map_or_else(String::new, |field| field.column(&self.field));
        let names = if field.is_some_and(|field| field.optional) {
            format!("row.{column} == Some(user.id)")
        } else {
            format!("row.{column} == user.id")
        };
        Theirs {
            names,
            any: Access::Roles(self.any.clone()).rust().unwrap_or_default(),
            says: entity::quote(&self.says),
        }
    }

    /// Its table in a spec.
    fn text(&self) -> String {
        format!(
            "\n[mine]\nfield = {}\nany = {}\nsays = {}\n",
            entity::quote(&self.field),
            entity::list(&self.any),
            entity::quote(&self.says)
        )
    }
}

impl Record for Action {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("action", &self.name, &self.about);
        let file = self.file();
        if KEPT.contains(&self.name.as_str()) || rules::is_keyword(&file) {
            out.push(format!(
                "`{}` names a file or a path that is not the action's",
                self.name
            ));
        }
        if !rules::is_label(&self.label) {
            out.push(format!(
                "the label `{}` is not one: letters, digits, spaces and `-`",
                self.label
            ));
        }
        match (&self.on, &self.path) {
            (Some(_), Some(_)) => out.push(
                "it has both `on` and `path`; one on a row has its path under the row's".to_owned(),
            ),
            (None, None) => out.push(
                "it has neither `on`, the entity whose row it is done to, nor a `path`".to_owned(),
            ),
            (None, Some(path)) => out.extend(page::unaddressed(path)),
            (Some(_), None) => {}
        }
        if self.mine.is_some() && self.access == Access::Anyone {
            out.push(
                "`[mine]` holds it to the rows that name a signed-in user, and it is for anyone"
                    .to_owned(),
            );
        }
        if self.on.is_none() && self.when.is_some() {
            out.push("`[when]` says which rows it is for, and it is `on` none".to_owned());
        }
        if self.on.is_none() && self.mine.is_some() {
            out.push("`[mine]` says whose rows it is for, and it is `on` none".to_owned());
        }
        if let Some(done) = &self.done
            && (done.trim().is_empty() || done.chars().any(char::is_control))
        {
            out.push("`done` says nothing, on one line, of what was done".to_owned());
        }
        if self.writes.is_empty() {
            out.push("`writes` names no entity; an action writes at least one".to_owned());
        }
        for (nth, one) in self.writes.iter().enumerate() {
            if self.writes.iter().take(nth).any(|earlier| earlier == one) {
                out.push(format!("`writes` names `{one}` twice"));
            }
        }
        out.extend(self.unposted());
        out
    }
}

impl Action {
    /// Its name in snake case: its files', and what its own refusal is at.
    fn file(&self) -> String {
        rules::snake(&self.name)
    }

    /// What its spec says it does to the row it is on.
    fn says(&self) -> does::Says<'_> {
        does::Says {
            sets: &self.sets,
            clears: &self.clears,
            deletes: self.deletes,
        }
    }

    /// Its name in kebab case.
    fn kebab(&self) -> String {
        self.file().replace('_', "-")
    }

    /// Its page's name, whether it has one or is a button alone.
    fn page(&self) -> String {
        format!("{FOLDER}/{}", self.kebab())
    }

    /// Whether it has a page with a form. One on a row that asks for nothing is a
    /// button.
    const fn has_form(&self) -> bool {
        self.on.is_none() || !self.fields.is_empty()
    }

    /// Its fields as those of an entity, whose rules for a field are its too.
    fn spec(&self) -> entity::Spec {
        entity::Spec::of_fields(&self.name, self.fields.clone())
    }

    /// What its form cannot have, one line each.
    fn unposted(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.fields.is_empty() {
            out.extend(self.spec().problems());
        }
        for (name, field) in &self.fields {
            let what = format!("field `{name}`");
            let column = field.column(name);
            if RESERVED.contains(&name.as_str())
                || RESERVED.contains(&column.as_str())
                || column == self.file()
            {
                out.push(format!("{what} has a name the recipe's own code uses"));
            }
            if field.ty == Type::Json {
                out.push(format!(
                    "{what} is a `json`, which no form has a control for"
                ));
            }
            if entity::is_files(field.ty) {
                out.push(format!(
                    "{what} holds files, which an action does not take; the row's page of a crud \
                     adds one"
                ));
            } else if !field.is_posted() {
                out.push(format!(
                    "{what} is set by the app, and an action asks for what it posts alone"
                ));
            }
            if field.searches() {
                out.push(format!(
                    "{what} says `search`, and an action's reference offers each row it may name"
                ));
            }
            if field.read.is_some() {
                out.push(format!(
                    "{what} says who may `read` it, and whoever runs an action fills all of its \
                     form in"
                ));
            }
        }
        for name in self.only.keys() {
            let is_reference = self
                .fields
                .iter()
                .any(|(other, field)| other == name && field.ty == Type::Reference);
            if !is_reference {
                out.push(format!(
                    "`[only.{name}]` is of no `reference` among its fields"
                ));
            }
        }
        out
    }

    /// Why its `[mine]` says nothing of the rows of `target`, in an app with the
    /// `roles`, one line each.
    fn mined(&self, target: Option<&entity::Spec>, roles: &[String]) -> Vec<String> {
        let (Some(mine), Some(target)) = (&self.mine, target) else {
            return Vec::new();
        };
        if target.owner.is_some() {
            return vec![format!(
                "`[mine]`: `{}` has an `owner`, whose rows are theirs alone already",
                target.name
            )];
        }
        mine.problems(target, roles)
    }

    /// Why its field `name`, a member of the staff, cannot be, in an app with the
    /// `roles`, one line each.
    fn staffed(&self, name: &str, roles: &[String]) -> Vec<String> {
        let what = format!("field `{name}` is a member of the staff");
        let mut out = Vec::new();
        if self.access == Access::Anyone {
            out.push(format!(
                "{what}, whose names an action for anyone would show to anyone"
            ));
        }
        if roles.is_empty() {
            out.push(format!(
                "{what}, a user with a role, and the app has no role; `ignibyte make:role` makes \
                 one"
            ));
        }
        if let Some(only) = self.only.get(name) {
            out.extend(only.role_problems(&format!("[only.{name}]"), roles));
        }
        out
    }

    /// Why the row it is on, a row of `target`, has no page to offer it, and why
    /// what its spec says it does to that row cannot be, in an app with the
    /// entities `all`, those `with` a crud, one line each.
    fn on_problems(
        &self,
        target: Option<&entity::Spec>,
        all: &[Listed<'_>],
        with: &[Listed<'_>],
    ) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(target) = target
            && !with.iter().any(|(_, spec)| spec.name == target.name)
        {
            out.push(format!(
                "`on`: `{0}` has no crud, so a row of it has no page for the button; `ignibyte \
                 make:crud {0}` makes it",
                target.name
            ));
        }
        let referring: Vec<String> = target
            .map(|target| {
                all.iter()
                    .filter(|(_, spec)| {
                        spec.fields.iter().any(|(_, field)| {
                            field.ty == Type::Reference
                                && field.to.as_deref() == Some(&target.name)
                                && field.on_delete() == entity::OnDelete::Restrict
                        })
                    })
                    .map(|(_, spec)| format!("`{}`", spec.name))
                    .collect()
            })
            .unwrap_or_default();
        out.extend(does::problems(
            self.says(),
            target,
            &self.fields,
            &self.writes,
            self.is_public(),
            &referring,
        ));
        out
    }

    /// The path of its routes, in an app where it is on `target`, and for
    /// anyone under `opened`.
    fn path(&self, target: Option<&entity::Spec>, opened: Option<&Opened>) -> String {
        match (target, opened, &self.path) {
            (Some(_), Some(opened), _) => format!("{}/{{id}}/{}", opened.under, self.kebab()),
            (Some(target), None, _) => format!("/{}/{{id}}/{}", target.table, self.kebab()),
            (None, _, path) => path.clone().unwrap_or_default(),
        }
    }

    /// When the page of a row offers it, whose half is the module `file`: who may
    /// run it, which rows it is for, and whose; none when it always does.
    fn offered_if(&self, file: &str) -> Option<String> {
        let mut tests = Vec::new();
        if self.access.rust().is_some() {
            tests.push(format!("roles::may(half::{file}::ACCESS, user)"));
        }
        if self.when.is_some() {
            tests.push(format!("half::{file}::is_for(row)"));
        }
        if self.mine.is_some() {
            tests.push(format!("half::{file}::is_theirs(user, row)"));
        }
        match tests.as_slice() {
            [] => None,
            [one] => Some(one.clone()),
            _ => Some(format!("({})", tests.join(" && "))),
        }
    }

    /// Whether it is for anyone, on a row of an entity's `[public]`.
    fn is_public(&self) -> bool {
        self.on.is_some() && self.access == Access::Anyone
    }

    /// The row's page for anyone it is under, in the app at `root`: none for one
    /// that is not for anyone on a row, or with no such page.
    ///
    /// # Errors
    ///
    /// What [`page::opened`] returns.
    fn opened(&self, root: &Path) -> Result<Option<Opened>, Error> {
        let Some(on) = self.on.as_deref().filter(|_| self.is_public()) else {
            return Ok(None);
        };
        Ok(page::opened_page(root, on)?.map(|(under, file)| Opened { under, file }))
    }

    /// What it, whose spec is at `at`, is refused for in an app with the entities
    /// `all`, those `with` a crud, and the `roles` and `checks`.
    fn misplaced(
        &self,
        at: &str,
        all: &[Listed<'_>],
        with: &[Listed<'_>],
        roles: &[String],
        checks: &[part::Check],
    ) -> Vec<String> {
        let mut out = self.access.problems("access", roles);
        out.extend(part::unchecked(&self.fields, checks));
        let has_user = all.iter().any(|(_, spec)| spec.name == USER);
        let staff: Vec<&String> = self
            .fields
            .iter()
            .filter(|(_, field)| {
                field.ty == Type::Reference && field.to.as_deref() == Some(USER) && !has_user
            })
            .map(|(name, _)| name)
            .collect();
        for name in &staff {
            out.extend(self.staffed(name, roles));
        }
        let found = |name: &str| all.iter().find(|(_, spec)| spec.name == name);
        let mut known = |what: &str, name: &str| match found(name) {
            Some((path, _)) if module::of(path).is_some() => {
                out.push(format!(
                    "{what} `{name}` is a module's, whose rows are its own to write"
                ));
                None
            }
            Some((_, spec)) => Some(*spec),
            None if name == "User" && what != "`writes`:" => {
                out.push(format!(
                    "{what} refers to a user, whom an action is given as who posted it: the body \
                     has them as `user`, so take the field out"
                ));
                None
            }
            None => {
                out.push(format!(
                    "{what} `{name}` is no entity of the app; `ignibyte make:entity {name} …` \
                     makes one"
                ));
                None
            }
        };
        for name in &self.writes {
            known("`writes`:", name);
        }
        let target = self.on.as_deref().and_then(|name| known("`on`:", name));
        let mut read: Vec<(String, &entity::Spec, Option<&When>)> = Vec::new();
        read.extend(target.map(|spec| ("`[when]`".to_owned(), spec, self.when.as_ref())));
        for (name, field) in &self.fields {
            if field.ty == Type::Reference && !staff.contains(&name) {
                let to = field.to.as_deref().unwrap_or_default();
                let spec = known(&format!("field `{name}`:"), to);
                read.extend(
                    spec.map(|spec| (format!("`[only.{name}]`"), spec, self.only.get(name))),
                );
            }
        }
        if let Some(target) = target.filter(|spec| self.is_public() && spec.public.is_none()) {
            out.push(format!(
                "it is for anyone, and `{}` has no `[public]`, whose rows alone anyone may see",
                target.name
            ));
        }
        for (what, spec, when) in read {
            // A row anyone may see is the `[public]`'s, which the lock holds it to.
            let is_on = what == "`[when]`";
            if !(self.access.is_within(spec.readers()) || is_on && self.is_public()) {
                out.push(format!(
                    "it is for {}, and shows a row of `{}`, which {} may read",
                    self.access,
                    spec.name,
                    spec.readers()
                ));
            }
            if let Some(when) = when {
                out.extend(when.problems(&what, spec));
            }
        }
        for (name, field) in &self.fields {
            if field.ty == Type::Reference && crud::reference(name, field, all).is_none() {
                out.push(format!(
                    "field `{name}`: its choices are named by a `string` field that every row has \
                     and everyone who reads it sees, and `{}` has none",
                    field.to.as_deref().unwrap_or_default()
                ));
            }
            if target.is_some_and(|spec| spec.file() == *name) {
                out.push(format!(
                    "field `{name}` is called as the row it is on, which the body is given too"
                ));
            }
        }
        out.extend(self.mined(target, roles));
        out.extend(self.on_problems(target, all, with));
        out.into_iter()
            .map(|line| format!("{at}: {line}"))
            .collect()
    }

    /// The spec's text, as `make:action` writes it.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\nlabel = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.about),
            entity::quote(&self.label)
        );
        for (key, value) in [("on", &self.on), ("path", &self.path)] {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {}\n", entity::quote(value)));
            }
        }
        out.push_str(&format!(
            "access = {}\n{}",
            self.access,
            entity::array("writes", &self.writes)
        ));
        if self.is_destructive {
            out.push_str("is_destructive = true\n");
        }
        if let Some(done) = &self.done {
            out.push_str(&format!("done = {}\n", entity::quote(done)));
        }
        if let Some(when) = &self.when {
            out.push_str(&when.text("when"));
        }
        if let Some(mine) = &self.mine {
            out.push_str(&mine.text());
        }
        if !self.fields.is_empty() {
            out.push_str(&format!(
                "\n[fields]\n{}",
                entity::fields_text(&self.fields)
            ));
        }
        for (name, when) in &self.only {
            out.push_str(&when.text(&format!("only.{name}")));
        }
        out.push_str(&does::text(self.says()));
        out
    }

    /// The rows its body is given: the one it is on, then the form's.
    fn rows(&self, target: Option<&entity::Spec>, all: &[Listed<'_>]) -> Vec<Row> {
        let written = |model: &str| self.writes.iter().any(|one| one == model);
        let mut out: Vec<Row> = target
            .map(|spec| {
                let owner = spec.owner.as_ref().map(|owner| format!("{owner}_id"));
                let mine = self.mine.as_ref().map(|mine| mine.theirs(spec));
                Row {
                    name: spec.file(),
                    model: spec.name.clone(),
                    column: None,
                    owner,
                    shows: String::new(),
                    optional: false,
                    lower: spec.file().replace('_', " "),
                    written: written(&spec.name),
                    when: self.when.as_ref().map(|when| when.fit(spec)),
                    members: false,
                    named: None,
                    mine,
                    public: spec
                        .public
                        .as_ref()
                        .filter(|_| self.is_public())
                        .and_then(|one| one.filter(spec)),
                }
            })
            .into_iter()
            .collect();
        for (name, field) in &self.fields {
            let Some(reference) = crud::reference(name, field, all) else {
                continue;
            };
            let spec = all.iter().find(|(_, spec)| spec.name == reference.model);
            let only = self.only.get(name);
            let when = only.zip(spec);
            let Reference {
                relation,
                column,
                model,
                shows,
                owner,
                optional,
                lower,
                members,
                ..
            } = reference;
            out.push(Row {
                name: relation,
                column: Some(column),
                members,
                named: only.filter(|_| members).map(|only| only.named(name)),
                mine: None,
                public: None,
                owner,
                shows,
                optional,
                lower,
                written: written(&model),
                when: when.map(|(when, (_, spec))| when.fit(spec)),
                model,
            });
        }
        out
    }

    /// What the form says of each unique index of what it writes: at the field of
    /// that name when it has one, and otherwise of the whole.
    fn uniques(&self, all: &[Listed<'_>]) -> Vec<Unique> {
        let columns: Vec<String> = self
            .fields
            .iter()
            .map(|(name, field)| field.column(name))
            .collect();
        let written = all
            .iter()
            .filter(|(_, spec)| self.writes.contains(&spec.name));
        let mut out: Vec<Unique> = written
            .flat_map(|(_, spec)| crud::uniques(spec, spec.owner.as_deref().unwrap_or_default()))
            .collect();
        for unique in &mut out {
            if !columns.contains(&unique.field) {
                unique.field = self.file();
            }
        }
        out
    }

    /// What the templates are given, when its spec is at `at`. `all` are the app's
    /// entities.
    fn view(&self, at: &str, all: &[Listed<'_>], opened: Option<&Opened>) -> View {
        let target = self.on.as_ref();
        let target = target.and_then(|name| all.iter().find(|(_, spec)| spec.name == *name));
        let target = target.map(|(_, spec)| *spec);
        let spec = self.spec();
        let (file, path) = (self.file(), self.path(target, opened));
        let rows = self.rows(target, all);
        let mut locks = rows.clone();
        locks.sort_by(|left, right| (&left.model, &left.name).cmp(&(&right.model, &right.name)));
        let chosen: Vec<Row> = rows
            .iter()
            .filter(|row| row.column.is_some())
            .cloned()
            .collect();
        let fields: Vec<Input> = self
            .fields
            .iter()
            .map(|(name, field)| {
                crud::input(
                    &spec,
                    name,
                    field,
                    crud::reference(name, field, all).as_ref(),
                )
            })
            .collect();
        let enums: Vec<Enumeration> = self
            .fields
            .iter()
            .filter(|(_, field)| field.ty == Type::Enum)
            .map(|(name, field)| entity::enumeration(&spec, name, field))
            .collect();
        let first = fields.first().map(|field| field.name.clone());
        let signed = self.access != Access::Anyone;
        let uniques = self.uniques(all);
        let about = self.about.trim_end_matches('.');
        View {
            off: None,
            does: target
                .filter(|_| self.says().is_declared())
                .map(|target| does::body(self.says(), target, &self.fields)),
            title: entity::quote(&self.label),
            done: entity::quote(self.done.as_deref().unwrap_or("Done.")),
            offered_if: self.offered_if(&file),
            spec: at.to_owned(),
            page: format!("pages.{FOLDER}.{}", self.kebab()),
            offered: path.replace("{id}", "{}"),
            action: path.replace("{id}", "{form.id}"),
            cancel: target.map(|spec| match opened {
                Some(opened) => format!("{}/{{form.id}}", opened.under),
                None => format!("/{}/{{form.id}}", spec.table),
            }),
            signed,
            roles: self.access.rust(),
            form: self.has_form(),
            is_destructive: self.is_destructive || self.deletes,
            refusal: first.clone().unwrap_or_else(|| file.clone()),
            first: first.unwrap_or_else(|| "field".to_owned()),
            said: if fields.iter().any(Input::is_number) {
                "Field, Kind, Unit"
            } else {
                "Field, Kind"
            },
            uses: self.uses(&rows, !enums.is_empty(), !uniques.is_empty()),
            models: models(&rows, all, self.when.as_ref(), &self.only, signed),
            enums,
            needs: Needs::of(&self.fields),
            uniques,
            on: target.map(|spec| On {
                model: spec.name.clone(),
                file: spec.file(),
                table: spec.table.clone(),
                when: self.when.as_ref().map(|when| when.fit(spec)),
                mine: self.mine.as_ref().map(|mine| mine.theirs(spec)),
                public: opened.map(|opened| opened.file.clone()),
            }),
            name: self.name.clone(),
            kebab: self.kebab(),
            about: format!("{about}."),
            file,
            path,
            fields,
            rows,
            locks,
            chosen,
        }
    }

    /// The `use` lines of other crates its half needs.
    fn uses(&self, rows: &[Row], has_enums: bool, has_uniques: bool) -> Vec<String> {
        let mut out = vec![
            "use laravel::db;",
            "use laravel::model::update;",
            "use laravel::prelude::*;",
            "use laravel::str::Uuid;",
        ];
        if self.access != Access::Anyone {
            out.push("use laravel::auth::Authenticated;");
        }
        if self.on.is_some() || self.has_form() {
            out.push("use laravel::str;");
        }
        let refuses = rows
            .iter()
            .any(|row| row.column.is_some() || row.when.is_some() || row.mine.is_some());
        if refuses || has_uniques {
            out.push("use laravel::validation::invalid;");
        }
        if has_enums {
            out.push("use laravel::Enum;");
            out.push("use serde::{Deserialize, Serialize};");
        } else if self.has_form() {
            out.push("use serde::Serialize;");
        }
        for (_, field) in &self.fields {
            out.extend(crud::used(field.ty).into_iter().chain(field.rule_use()));
        }
        out.sort_unstable();
        out.dedup();
        out.into_iter().map(str::to_owned).collect()
    }
}

/// The models the half of an action names, whose `rows` are of `all`: each row's,
/// the enum of each of `when` and `only`, and a signed-in user's.
fn models(
    rows: &[Row],
    all: &[Listed<'_>],
    when: Option<&When>,
    only: &BTreeMap<String, When>,
    signed: bool,
) -> String {
    let mut out: Vec<String> = rows.iter().map(|row| row.model.clone()).collect();
    if signed {
        out.push("User".to_owned());
    }
    for row in rows {
        let held = if row.column.is_none() {
            when
        } else {
            only.get(&row.name)
        };
        let spec = all.iter().find(|(_, spec)| spec.name == row.model);
        out.extend(
            held.zip(spec)
                .map(|(when, (_, spec))| entity::enum_name(spec, &when.field)),
        );
        // The filter of the rows anyone may see names its enum.
        let public = spec.and_then(|(_, spec)| spec.public.as_ref().map(|one| one.kind(spec)));
        out.extend(public.filter(|_| row.public.is_some()).flatten());
    }
    joined(out)
}

/// `names`, each once, as the items of a `use` list.
fn joined(mut names: Vec<String>) -> String {
    names.sort();
    names.dedup();
    names.join(", ")
}

/// The app's actions, each with its spec's path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
fn all(root: &Path) -> Result<Vec<(String, Action)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// The tables whose rows have an action on them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn tables(root: &Path, entities: &[Listed<'_>]) -> Result<Vec<String>, Error> {
    let actions = all(root)?;
    Ok(entities
        .iter()
        .filter(|(_, spec)| {
            actions
                .iter()
                .any(|(_, action)| action.on.as_ref() == Some(&spec.name) && !action.is_public())
        })
        .map(|(_, spec)| spec.table.clone())
        .collect())
}

/// The routes of the rows' pages that offer an action: each crud's row page whose
/// entity a signed-in user's action is on, and each row's page for anyone whose
/// entity an action for anyone is on.
///
/// # Errors
///
/// What [`all`] and [`page::opened_page`] return.
pub(crate) fn offered(root: &Path, entities: &[Listed<'_>]) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = tables(root, entities)?
        .into_iter()
        .map(|table| format!("/{table}/{{id}}"))
        .collect();
    for (_, action) in all(root)? {
        if let Some(opened) = action.opened(root)? {
            out.push(format!("{}/{{id}}", opened.under));
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The entities an action for anyone is on, whose row's page for anyone offers
/// it.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn publicly(root: &Path) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = all(root)?
        .into_iter()
        .filter(|(_, action)| action.is_public())
        .filter_map(|(_, action)| action.on)
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// An action a signed-in user runs on a row, as a scenario's helper does it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Offered {
    /// Its name: `SendParcel`.
    pub(crate) name: String,
    /// What it does.
    pub(crate) about: String,
    /// What its button or link on the row's page says.
    pub(crate) label: String,
    /// Whether it has a page with a form, which its link opens.
    pub(crate) form: bool,
    /// What its post says when it is done.
    pub(crate) done: String,
}

/// The actions a signed-in user runs on a row.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn offered_on_rows(root: &Path) -> Result<Vec<Offered>, Error> {
    Ok(all(root)?
        .into_iter()
        .filter(|(_, action)| action.on.is_some() && !action.is_public())
        .map(|(_, action)| Offered {
            form: action.has_form(),
            done: action.done.clone().unwrap_or_else(|| "Done.".to_owned()),
            name: action.name,
            about: action.about,
            label: action.label,
        })
        .collect())
}

/// The path of each action that is on no row, with its spec's.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn paths(root: &Path) -> Result<Vec<(String, String)>, Error> {
    Ok(all(root)?
        .into_iter()
        .filter_map(|(at, action)| Some((action.path?, at)))
        .collect())
}

/// `ignibyte make:action`: the action `given` describes, and the page of the row
/// it is on with its button.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused; [`Error::Refused`] when the app has no
/// shell or one of its files; [`Error::Drift`] when the app is behind its specs
/// already, whose changes are not this command's to write; and what
/// [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, which an action's page stands in; run `ignibyte make:shell` \
             first"
                .to_owned(),
        ));
    }
    let (fields, mut problems) = entity::field_lines(&given.fields);
    let words = rules::snake(given.name);
    let path = given.path.map(str::to_owned);
    let action = Action {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        label: given
            .label
            .map_or_else(|| rules::sentence(&words), str::to_owned),
        path: path.or_else(|| {
            let begun = format!("/{}", words.replace('_', "-"));
            given.on.is_none().then_some(begun)
        }),
        on: given.on.map(str::to_owned),
        access: given.access.map_or(Access::User, Access::parse),
        writes: given.writes,
        is_destructive: false,
        when: None,
        fields,
        only: BTreeMap::new(),
        done: given.done.map(str::to_owned),
        mine: None,
        sets: does::given(&given.sets).map_err(|problem| Error::Specs(vec![problem]))?,
        clears: given.clears,
        deletes: given.deletes,
    };
    problems.extend(action.problems());
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let recipe = catalog::recipe("action")?;
    let at = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &words)])?;
    let mut actions = all(root)?;
    let new = (at.clone(), action);
    actions.push(new.clone());
    let refused = refused(root, &actions)?;
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    entity::regenerate(root, Drops::Refused, None, Mode::Check)?;
    let own: Vec<Planned> = plan(root, &[new])?
        .into_iter()
        .filter(|one| one.kind == Kind::Seam)
        .collect();
    record::absent(root, &format!("make:action {}", given.name), &own)?;
    actions.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut plan = plan(root, &actions)?;
    let migration = recipe.output("migration")?;
    let is_first = engine::read(&root.join(&recipe.output(MARK)?.path))?.is_none();
    if is_first {
        let version = entity::version(root, given.at)?;
        let mut first = outputs::planned(&recipe, migration)?;
        first.path = render::path(&recipe, &migration.path, &[("version", &version)])?;
        plan.push(first);
    }
    let mut out = engine::apply(root, &plan, mode)?;
    if mode == Mode::Write {
        out.extend(entity::regenerate(root, Drops::Refused, None, mode)?);
    }
    Ok(out)
}

/// Why an action of `actions` cannot be, in the app at `root`, one line each.
fn refused(root: &Path, actions: &[(String, Action)]) -> Result<Vec<String>, Error> {
    let specs = entity::specs(root)?;
    let all = listed(&specs);
    let with = crud::with(root, &all)?;
    let (roles, checks) = (role::names(root)?, part::checks(root)?);
    let mut out = Vec::new();
    for (nth, (at, action)) in actions.iter().enumerate() {
        out.extend(action.misplaced(at, &all, &with, &roles, &checks));
        if let Some(on) = action.on.as_deref().filter(|_| action.is_public())
            && action.opened(root)?.is_none()
        {
            out.push(format!(
                "{at}: it is for anyone on a row of `{on}`, which has no page for anyone by its \
                 id; `ignibyte make:page <Name> --path /<words>/{{{}}} --access anyone` makes one",
                rules::snake(on)
            ));
        }
        let Some(path) = &action.path else {
            continue;
        };
        out.extend(
            page::taken(root, path, &all)?
                .into_iter()
                .map(|line| format!("{at}: {line}")),
        );
        let earlier = actions
            .iter()
            .take(nth)
            .find(|(_, other)| other.path.as_ref() == Some(path));
        if let Some((other, _)) = earlier {
            out.push(format!("{at}: the path `{path}` is {other}'s"));
        }
    }
    Ok(out)
}

/// `specs` as the other recipes read them.
fn listed(specs: &[(String, entity::Spec)]) -> Vec<Listed<'_>> {
    specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect()
}

/// What `regenerate` writes for the app's actions; nothing in an app that never
/// had one.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("action")?;
    let actions = all(root)?;
    // With the last one gone, what declared them is rewritten empty.
    if actions.is_empty() && engine::read(&root.join(&recipe.output(MARK)?.path))?.is_none() {
        return Ok(Vec::new());
    }
    let mut refused = refused(root, &actions)?;
    for (at, action) in actions
        .iter()
        .filter(|(_, action)| action.says().is_declared())
    {
        let path = render::path(
            &recipe,
            &recipe.output("does")?.path,
            &[("file", &action.file())],
        )?;
        let held = engine::read(&root.join(&path))?;
        if held.is_some_and(|text| !written::is_generated(&text)) {
            refused.push(format!(
                "{at}: `{path}` is the app's, with no `@generated` line, and its spec now says what \
                 it does: move what the body does into `sets`, `clears` or `deletes`, then delete \
                 the file"
            ));
        }
    }
    if refused.is_empty() {
        plan(root, &actions)
    } else {
        Err(Error::Specs(refused))
    }
}

/// The routes the recipe writes. One that is a button alone has no page.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    let specs = entity::specs(root)?;
    let mut out = Vec::new();
    for (_, action) in all(root)? {
        let target = action.on.as_ref();
        let target = target.and_then(|name| specs.iter().find(|(_, spec)| spec.name == *name));
        let opened = action.opened(root)?;
        let route = |method: &'static str, function: &str| Served {
            method,
            uri: action.path(target.map(|(_, spec)| spec), opened.as_ref()),
            handler: format!("half::{}::{function}", action.file()),
            page: action.has_form().then(|| action.page()),
            action: Some(action.name.clone()),
            files: None,
            feed: None,
            choices: None,
            roles: action.access.roles().to_vec(),
        };
        if action.has_form() {
            out.push(route("GET", "show"));
        }
        out.push(route("POST", "submit"));
    }
    Ok(out)
}

/// The app's actions as the surface names them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, action)| {
            let item = Item {
                name: action.name,
                about: Some(action.about),
                writes: action.writes,
                path,
                ..Item::default()
            };
            ("action", item)
        })
        .collect())
}

/// The actions' pages whose layout is not the app's.
///
/// # Errors
///
/// What [`compose::fixed`] returns.
pub(crate) fn framed(root: &Path, library: &Library) -> Result<Vec<Framed>, Error> {
    let specs = entity::specs(root)?;
    let all_of = listed(&specs);
    let mut out = Vec::new();
    for (at, action) in all(root)?.iter().filter(|(_, action)| action.has_form()) {
        let view = action.view(at, &all_of, action.opened(root)?.as_ref());
        let (_, made) = composed(root, library, &view)?;
        out.extend(made.layout.map(|layout| Framed {
            view: view.page,
            layout,
            path: None,
            home: None,
        }));
    }
    Ok(out)
}

/// The page of the form of the action `view` is of: its spec, and its template.
fn composed(
    root: &Path,
    library: &Library,
    view: &View,
) -> Result<(Planned, compose::Made), Error> {
    let recipe = catalog::recipe("action")?;
    let names = [("file", view.file.as_str()), ("kebab", view.kebab.as_str())];
    let spec = outputs::rendered(&recipe, recipe.output("page-spec")?, &names, view)?;
    let target = Target {
        command: "ignibyte make:action",
        recipe: &recipe.id,
        path: render::path(&recipe, &recipe.output("page")?.path, &names)?,
        route: Some(&view.path),
    };
    let made = compose::fixed(root, &spec, target, library)?;
    Ok((spec, made))
}

/// The half of each action of the app, as the recipe writes it with `off`, the column of a
/// member who was turned off, or with none.
///
/// # Errors
///
/// [`Error::Recipe`] when a template cannot be rendered, and what reading the app's specs
/// returns.
pub(crate) fn halves(root: &Path, off: Option<&'static str>) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("action")?;
    let specs = entity::specs(root)?;
    let listed = listed(&specs);
    let mut out = Vec::new();
    for (at, action) in &all(root)? {
        let view = View {
            off,
            ..action.view(at, &listed, action.opened(root)?.as_ref())
        };
        let names = [("file", view.file.as_str())];
        out.push(outputs::rendered(
            &recipe,
            recipe.output("half")?,
            &names,
            &view,
        )?);
    }
    Ok(out)
}

/// Everything the recipe writes for `actions`, but the first one's migration.
fn plan(root: &Path, actions: &[(String, Action)]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("action")?;
    let library = library::shelf(root)?;
    let specs = entity::specs(root)?;
    let all = listed(&specs);
    let mut out = Vec::new();
    let mut views = Vec::new();
    let off = page::has_members(root)?.then_some(members::OFF);
    for (at, action) in actions {
        let view = View {
            off,
            ..action.view(at, &all, action.opened(root)?.as_ref())
        };
        out.push(Planned {
            path: at.clone(),
            kind: recipe.output("spec")?.kind,
            recipe: recipe.id.clone(),
            text: action.text(),
            region: None,
            anchor: None,
        });
        let names = [("file", view.file.as_str())];
        let body = if view.does.is_some() { "does" } else { "body" };
        for id in [body, "half"] {
            out.push(outputs::rendered(
                &recipe,
                recipe.output(id)?,
                &names,
                &view,
            )?);
        }
        if action.has_form() {
            let (spec, made) = composed(root, &library, &view)?;
            out.extend([spec, made.planned]);
        }
        views.push(view);
    }
    out.push(outputs::rendered(
        &recipe,
        recipe.output(MARK)?,
        &[],
        &declared(views),
    )?);
    for id in ["posts", "module-wire", "routes-wire"] {
        out.push(outputs::planned(&recipe, recipe.output(id)?)?);
    }
    Ok(out)
}

/// What the template that declares `actions` is given.
fn declared(actions: Vec<View>) -> Listing {
    let mut acted: BTreeMap<String, Acted> = BTreeMap::new();
    let mut publicly: BTreeMap<String, Acted> = BTreeMap::new();
    for view in &actions {
        if let Some(on) = &view.on {
            let into = if on.public.is_some() {
                &mut publicly
            } else {
                &mut acted
            };
            let held = into.entry(on.table.clone()).or_insert_with(|| Acted {
                table: on.table.clone(),
                model: on.model.clone(),
                roled: false,
                asks: false,
                actions: Vec::new(),
            });
            held.roled |= view.roles.is_some();
            held.asks |= view.roles.is_some() || on.mine.is_some();
            held.actions.push(view.clone());
        }
    }
    let acted: Vec<Acted> = acted.into_values().collect();
    let publicly: Vec<Acted> = publicly.into_values().collect();
    let mut models: Vec<String> = acted
        .iter()
        .chain(&publicly)
        .map(|one| one.model.clone())
        .collect();
    if !acted.is_empty() {
        models.push("User".to_owned());
    }
    Listing {
        signed: actions.iter().any(|one| one.signed),
        only: actions.iter().any(|one| one.roles.is_some()),
        roled: acted.iter().any(|one| one.roled),
        models: joined(models),
        acted,
        publicly,
        actions,
    }
}
