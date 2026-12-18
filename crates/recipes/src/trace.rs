//! `ignibyte trace`: the product model held to the app's committed surface,
//! both ways. What the app has and the model does not tell is named, and so
//! is what the model tells and the app does not have, and a scenario whose spec
//! proves nothing.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::error::Error;
use crate::product::{self, KINDS, Model};
use crate::role;
use crate::scenarios;
use crate::surface;
use crate::wiki;

/// What opens the path of a handler that is Laravel's own.
const FRAMEWORK: &str = "laravel::";

/// What opens the line of a thing that is used and called untold.
const TWICE: &str = "told ";

/// One thing of the app's that a capability may use.
#[derive(Debug)]
struct Thing {
    /// Its kind and its name, as a capability uses it: `page:open-tasks`,
    /// `route:GET /open-tasks`.
    id: String,
    /// The page or the action a route is of: telling that tells the route.
    page: Option<String>,
    /// Whether it is the app's own, which the model must tell. Laravel's
    /// routes and commands may be used and need not be.
    own: bool,
}

/// Holds the model of the app at `root` to its committed surface.
///
/// # Errors
///
/// [`Error::Trace`] with a line for each difference; [`Error::Refused`] when
/// the app has no model or no surface; and [`Error::Specs`] when a file of
/// the model is refused.
pub(crate) fn run(root: &Path) -> Result<Vec<String>, Error> {
    let model = product::model(root)?;
    let things: Vec<Thing> = of(&surface::committed(root)?);
    let known = role::names(root)?;
    let mut faults = unbuilt(&model, &things, &known);
    faults.extend(roles(&model, &known));
    faults.extend(untold(&model, &things));
    faults.extend(unheld(&model));
    faults.extend(scenarios::unproved(root, &model.capabilities)?);
    if !faults.is_empty() {
        return Err(Error::Trace(faults));
    }
    Ok(vec![format!(
        "ignibyte trace: the model and the surface agree (capabilities {}, rules {}, things of the \
         app's own {})",
        model.capabilities.len(),
        model.rules.len(),
        things.iter().filter(|thing| thing.own).count()
    )])
}

/// The name of each thing the surface of the app at `root` has, as a
/// capability uses it; none when it has no surface yet.
///
/// # Errors
///
/// [`Error::Io`] when the surface cannot be read.
pub(crate) fn things(root: &Path) -> Result<Vec<String>, Error> {
    Ok(known(root)?.into_iter().map(|thing| thing.id).collect())
}

/// The things of the surface at `root`; none when there is none.
fn known(root: &Path) -> Result<Vec<Thing>, Error> {
    Ok(of(&surface::kept(root)?))
}

/// A line for each thing the app at `root` already has that its model leaves
/// out or tells twice. What a change is to take away is no fault: its model
/// in `before`, where the change began, told it.
///
/// # Errors
///
/// What [`product::model`] and [`surface::kept`] return.
pub(crate) fn unplanned(root: &Path, before: &Path) -> Result<Vec<String>, Error> {
    let things = known(root)?;
    let was = match product::model(before) {
        Ok(model) => untold(&model, &things),
        // With no model where it began, the change is to tell it all.
        Err(_) => return Ok(untold(&product::model(root)?, &things)),
    };
    let mut now = untold(&product::model(root)?, &things);
    now.retain(|line| line.starts_with(TWICE) || was.contains(line));
    Ok(now)
}

/// The things of the surface `lines`. The page of an action's form is told with
/// the action.
fn of(lines: &[Value]) -> Vec<Thing> {
    let mut out: Vec<Thing> = lines.iter().filter_map(thing).collect();
    for line in lines {
        if let (Some(page), Some(action)) = (wiki::text(line, "page"), wiki::text(line, "action")) {
            let id = format!("page:{page}");
            for thing in out.iter_mut().filter(|thing| thing.id == id) {
                thing.page = Some(format!("action:{action}"));
            }
        }
    }
    out
}

/// The thing the surface's `line` is of; none for a kind no capability
/// uses.
fn thing(line: &Value) -> Option<Thing> {
    let kind = wiki::text(line, "kind").filter(|kind| KINDS.contains(kind))?;
    let name = match kind {
        "route" => format!("{} {}", wiki::methods(line).join("|"), wiki::name(line)),
        _ => wiki::name(line).to_owned(),
    };
    Some(Thing {
        id: format!("{kind}:{name}"),
        page: wiki::text(line, "action")
            .map(|action| format!("action:{action}"))
            .or_else(|| wiki::text(line, "feed").map(|feed| format!("feed:{feed}")))
            .or_else(|| wiki::text(line, "page").map(|page| format!("page:{page}"))),
        own: match kind {
            "route" => !wiki::text(line, "handler")
                .unwrap_or_default()
                .starts_with(FRAMEWORK),
            "command" => wiki::text(line, "path").is_some(),
            _ => true,
        },
    })
}

/// A line for each thing the model tells that the app, whose roles are
/// `known`, does not have.
fn unbuilt(model: &Model, things: &[Thing], known: &[String]) -> Vec<String> {
    let has = |id: &str| {
        things.iter().any(|thing| thing.id == id) || known.iter().any(|role| role_id(role) == id)
    };
    let mut out = Vec::new();
    for (path, capability) in &model.capabilities {
        for used in capability.uses.iter().filter(|used| !has(used)) {
            out.push(format!(
                "unbuilt {used}: {path} uses it, and the app's surface does not have it; build \
                 it, or take it out"
            ));
        }
    }
    for one in model.product.untold.iter().filter(|one| !has(&one.thing)) {
        out.push(format!(
            "unbuilt {}: {} leaves it untold, and the app's surface does not have it; take it out",
            one.thing,
            product::FILE
        ));
    }
    out
}

/// The role `name` as `untold` names it: `role:admin`.
fn role_id(name: &str) -> String {
    format!("{}:{name}", product::ROLE)
}

/// A line for each of the app's roles `known` that does nothing of the
/// model's and is not left untold, for each that does and is, and for each
/// that does and is no role of the app's.
fn roles(model: &Model, known: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, capability) in &model.capabilities {
        if let Some(role) = capability.role().filter(|role| !known.contains(role)) {
            out.push(format!(
                "unbuilt role:{role}: {path} says it does it, and the app has no such role; \
                 `ignibyte make:role {role} --about …` makes it"
            ));
        }
    }
    for role in known {
        let acts = model
            .capabilities
            .iter()
            .any(|(_, capability)| capability.role() == Some(role));
        let id = role_id(role);
        let left = model.product.untold.iter().any(|one| one.thing == id);
        if acts && left {
            out.push(format!(
                "told {id}: a capability has it as its `actor`, and {} calls it untold; take it \
                 out there",
                product::FILE
            ));
        } else if !acts && !left {
            out.push(format!(
                "untold {id}: no capability has it as its `actor`; make the one that says what \
                 this role is for with `ignibyte make:capability … --actor {role}`, or list it in \
                 {} as `untold` with a reason",
                product::FILE
            ));
        }
    }
    out
}

/// A line for each thing of the app's own that no capability uses, and for
/// each that is called untold and is not.
fn untold(model: &Model, things: &[Thing]) -> Vec<String> {
    let used: BTreeSet<&str> = model
        .capabilities
        .iter()
        .flat_map(|(_, capability)| &capability.uses)
        .map(String::as_str)
        .collect();
    let left: BTreeSet<&str> = model
        .product
        .untold
        .iter()
        .map(|one| one.thing.as_str())
        .collect();
    let told = |id: &str| used.contains(id) || left.contains(id);
    let mut out: Vec<String> = used
        .intersection(&left)
        .map(|id| {
            format!(
                "{TWICE}{id}: a capability uses it, and {} calls it untold; take it out there",
                product::FILE
            )
        })
        .collect();
    for thing in things.iter().filter(|thing| thing.own) {
        if !told(&thing.id) && !thing.page.as_deref().is_some_and(told) {
            out.push(format!(
                "untold {}: no capability uses it; name it in the `uses` of the one that does, \
                 make that one with `ignibyte make:capability`, or list it in {} as `untold` \
                 with a reason",
                thing.id,
                product::FILE
            ));
        }
    }
    out
}

/// A line for each rule that no scenario of the model shows or no
/// capability keeps, and for each a capability names and the model does not
/// have.
fn unheld(model: &Model) -> Vec<String> {
    let mut out = Vec::new();
    for (path, rule) in &model.rules {
        let shown = model.capabilities.iter().any(|(_, capability)| {
            capability.scenarios.iter().any(|scenario| {
                rule.held_by == format!("{}{}/{}", product::SCENARIO, capability.name, scenario.id)
            })
        });
        if !shown {
            out.push(format!(
                "unheld {path}: `{}` is not a scenario of the model",
                rule.held_by
            ));
        }
        let kept = model
            .capabilities
            .iter()
            .any(|(_, capability)| capability.rules.contains(&rule.name));
        if !kept {
            out.push(format!(
                "unkept {path}: no capability has `{}` in its `rules`",
                rule.name
            ));
        }
    }
    for (path, capability) in &model.capabilities {
        for name in &capability.rules {
            if !model.rules.iter().any(|(_, rule)| rule.name == *name) {
                out.push(format!(
                    "unwritten rule `{name}`: {path} keeps it; `ignibyte make:rule {name}` \
                     writes it"
                ));
            }
        }
    }
    out
}
