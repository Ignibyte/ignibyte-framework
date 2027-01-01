//! The `members` recipe: its golden, whom its page is for, what follows a change of
//! the app's roles, and what the first such page changes of the app that was there.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the seed with the shell, two roles, and the page that lists the
/// users and adds one.
fn golden() -> PathBuf {
    support::folder("recipes/members/golden")
}

/// The app's roles.
const ROLES: [&[&str]; 2] = [
    &[
        "make:role",
        "admin",
        "--about",
        "Runs the place, and may do everything.",
        "--at",
        "2026_12_16_100000",
    ],
    &["make:role", "shift-lead", "--about", "Answers for a shift."],
];

/// The page.
const STAFF: &[&str] = &[
    "make:members",
    "Staff",
    "--access",
    "admin",
    "--icon",
    "users",
    "--at",
    "2026_12_17_100000",
];

#[test]
fn the_members_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("members-golden", &support::seed())?;
    let shell: &[&str] = &["make:shell"];
    for command in [shell, ROLES[0], ROLES[1], STAFF, &["regenerate", "--check"]] {
        support::done(&app, command)?;
    }
    support::hold(&golden(), &app)
}

#[test]
fn members_are_for_named_roles() -> Result<(), String> {
    let app = support::scratch("members-access", &golden())?;
    let make = |who: Option<&'static str>| {
        let mut all = vec!["make:members", "People"];
        all.extend(who.map(|who| ["--access", who]).into_iter().flatten());
        all
    };
    for who in [None, Some("user"), Some("anyone")] {
        support::refused(&app, &make(who), &["gives a user any role"])?;
    }
    support::refused(&app, &make(Some("boss")), &["`boss`, which is no role"])?;
    support::done(&app, &make(Some("shift-lead"))).map(|_| ())
}

#[test]
fn members_shows_a_users_name_email_and_role_alone() -> Result<(), String> {
    let app = support::scratch("members-fields", &golden())?;
    let spec = "pages/staff.page.toml";
    let columns = "columns = [\"name\", \"email\", \"role\"]";
    for (to, wanted) in [
        (
            "columns = [\"name\", \"password\"]",
            "the column `password` is no field of `User`",
        ),
        (
            "entity = \"User\"\ncolumns = [\"name\"]",
            "names an `entity`, which is itself",
        ),
    ] {
        support::edit(&app, spec, columns, to)?;
        support::refused(&app, &["regenerate"], &[wanted])?;
        support::edit(&app, spec, to, columns)?;
    }
    support::edit(&app, spec, columns, "columns = [\"name\", \"email\"]")?;
    support::done(&app, &["regenerate"])?;
    let half = support::tree(&app)?
        .remove("src/members/staff.rs")
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let row = half
        .split_once("struct Row {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(row, _)| row.split_whitespace().collect::<Vec<_>>().join(" "));
    if row.as_deref() == Some("id: u64, name: String, email: String,") {
        Ok(())
    } else {
        Err(format!(
            "a row holds {row:?}, and its columns are the name and the email"
        ))
    }
}

#[test]
fn a_new_role_may_be_given_at_once() -> Result<(), String> {
    let app = support::scratch("members-role", &golden())?;
    support::done(&app, &["make:role", "porter", "--about", "Carries."])?;
    support::done(&app, &["regenerate", "--check"])?;
    let roles = support::tree(&app)?
        .remove("src/roles/mod.rs")
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    if roles.contains("(\"porter\", \"Porter\")") {
        Ok(())
    } else {
        Err(format!(
            "the form offers other roles than the app has:\n{roles}"
        ))
    }
}

/// The page, in an app that has later migrations.
const LATER: &[&str] = &[
    "make:members",
    "Staff",
    "--access",
    "admin",
    "--at",
    "2026_12_18_100000",
];

/// What the action's golden has that offers the staff: a crud's form and an action's.
const OFFERING: [&str; 2] = ["src/crud/asset.rs", "src/actions/half/hand_over.rs"];

/// What a list of the staff asks once a member may be turned off.
const ACTIVE: &str = "deactivated_at.is_null()";

#[test]
fn the_first_members_page_changes_whom_the_forms_that_were_there_offer() -> Result<(), String> {
    let app = support::scratch(
        "members-following",
        &support::folder("recipes/action/golden"),
    )?;
    support::done(&app, &["regenerate"])?;
    let handlers = "src/http/handlers/assets.rs";
    let mine = "\n// A line of the app's own.\n";
    let read = |path: &str| fs::read_to_string(app.join(path)).map_err(|e| format!("{path}: {e}"));
    fs::write(app.join(handlers), read(handlers)? + mine)
        .map_err(|e| format!("{handlers}: {e}"))?;
    for path in OFFERING {
        if read(path)?.contains(ACTIVE) {
            return Err(format!(
                "{path} asks who is active in an app with no members page"
            ));
        }
    }
    let mut dry = LATER.to_vec();
    dry.push("--dry-run");
    let said = support::done(&app, &dry)?.stdout;
    support::done(&app, LATER)?;
    support::done(&app, &["regenerate", "--check"])?;
    for path in OFFERING {
        if !said.contains(path) {
            return Err(format!("the dry run does not name {path}:\n{said}"));
        }
        if !read(path)?.contains(ACTIVE) {
            return Err(format!("{path} still offers a member who was turned off"));
        }
    }
    if read(handlers)?.ends_with(mine) {
        Ok(())
    } else {
        Err(format!("{handlers}, a seam, was written over"))
    }
}

#[test]
fn the_first_members_page_writes_over_no_file_that_was_changed() -> Result<(), String> {
    for path in OFFERING {
        let app = support::scratch("members-drift", &support::folder("recipes/action/golden"))?;
        support::done(&app, &["regenerate"])?;
        let held = fs::read_to_string(app.join(path)).map_err(|e| format!("{path}: {e}"))?;
        fs::write(app.join(path), held + "\n// Changed by hand.\n")
            .map_err(|e| format!("{path}: {e}"))?;
        support::refused(&app, LATER, &[path, "so nothing was written"])?;
    }
    Ok(())
}
