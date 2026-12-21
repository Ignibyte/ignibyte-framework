//! The `dashboard` recipe: its golden, what it refuses of a panel, and what a
//! region that draws no panel, or one there is not, is told.

use std::path::PathBuf;

use crate::support;

/// The golden: the role recipe's, with a dashboard of its incidents for admins.
fn golden() -> PathBuf {
    support::folder("recipes/dashboard/golden")
}

/// A dashboard of the incidents: how many this month, by the notice they are
/// about, what they cost each month, the average cost by title, and how many and
/// what they cost each month of the range the reader chooses, and the days from a
/// notice to the incidents about it, in that range.
const DASHBOARD: &[&str] = &[
    "make:dashboard",
    "Insight",
    "--access",
    "admin",
    "--icon",
    "chart-column",
    "--panel",
    "incidents count of Incident during month:created_at good down",
    "--panel",
    "by_notice count of Incident by notice",
    "--panel",
    "cost sum:cost of Incident by month:created_at as columns last 6",
    "--panel",
    "by_title average:cost of Incident by title last 5",
    "--panel",
    "chosen count of Incident during range:created_at label Incidents in the range",
    "--panel",
    "chosen_cost sum:cost of Incident by month:created_at during range:created_at",
    "--panel",
    "reaction days:notice.created_at..created_at of Incident during range:created_at",
    "--panel",
    "yearly count of Incident by notice during year:created_at",
];

#[test]
fn the_dashboard_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("dashboard-golden", &support::folder("recipes/role/golden"))?;
    support::done(&app, DASHBOARD)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// `make:dashboard Other` for `access`, with the one `panel`.
fn other(access: &'static str, panel: &'static str) -> Vec<&'static str> {
    vec![
        "make:dashboard",
        "Other",
        "--access",
        access,
        "--panel",
        panel,
    ]
}

/// Each refused panel: who opens its page, the panel, and what is said.
const REFUSALS: [(&str, &str, &str); 23] = [
    (
        "shift-lead",
        "cost sum:cost of Incident",
        "the field `cost` is for some roles alone",
    ),
    (
        "user",
        "all count of Incident",
        "who may read `Incident` is",
    ),
    (
        "admin",
        "all count of Nothing",
        "the app has no entity `Nothing`",
    ),
    ("admin", "all sum:title of Incident", "`title` is no number"),
    (
        "admin",
        "all count of Incident by month:title",
        "`title` is no date",
    ),
    (
        "admin",
        "all count of Incident by cost",
        "a group is an `enum`",
    ),
    (
        "admin",
        "all count of Incident by month:created_at last 40",
        "it shows 2 to 24",
    ),
    ("admin", "all count", "the panel `all count` is not one"),
    (
        "admin",
        "all count of Incident good up",
        "it has a `good`, which is said of a number beside last month's",
    ),
    (
        "admin",
        "all count of Incident during range:title",
        "`title` is no date",
    ),
    (
        "admin",
        "all count of Incident by month:updated_at during range:created_at",
        "its months are of the range's date",
    ),
    (
        "admin",
        "all count of Incident by month:created_at during range:created_at last 6",
        "its range says its months",
    ),
    (
        "admin",
        "all count of Incident by month:created_at during year:created_at",
        "it is by month over the last twelve months",
    ),
    (
        "admin",
        "all count of Incident during year:title",
        "`title` is no date",
    ),
    (
        "admin",
        "all count of Incident during year:created_at good up",
        "it has a `good`",
    ),
    (
        "admin",
        "all days:created_at of Incident during month:created_at",
        "it shows `days`, which is one number",
    ),
    (
        "admin",
        "all days:created_at of Incident by title",
        "it shows `days`, which is one number",
    ),
    (
        "admin",
        "all days:title.created_at..created_at of Incident",
        "`title` is no reference of `Incident`'s",
    ),
    (
        "admin",
        "all days:reported_by.created_at..created_at of Incident",
        "`reported_by` refers to `User`, which is no entity of the app's",
    ),
    (
        "admin",
        "all days:notice.title..created_at of Incident",
        "`title` is no date of `Notice`'s",
    ),
    (
        "admin",
        "all days:notice.created_at of Incident",
        "so it ends on a date of the row's own",
    ),
    (
        "admin",
        "all days:created_at..notice.created_at of Incident",
        "a span ends on a date of the row's own",
    ),
    (
        "shift-lead",
        "all days:cause.created_at..created_at of Incident",
        "the field `cause` is for some roles alone",
    ),
];

#[test]
fn a_panel_that_cannot_be_read_or_tells_too_much_is_refused() -> Result<(), String> {
    let app = support::scratch("dashboard-refused", &golden())?;
    for (access, panel, wanted) in REFUSALS {
        support::refused(&app, &other(access, panel), &[wanted])?;
    }
    let module = support::scratch(
        "dashboard-module",
        &support::folder("recipes/module/golden"),
    )?;
    support::refused(
        &module,
        &other("user", "books count of Book"),
        &["is the module `library`'s"],
    )
}

#[test]
fn a_region_draws_each_panel_and_no_other() -> Result<(), String> {
    let app = support::scratch("dashboard-regions", &golden())?;
    let spec = "pages/insight.page.toml";
    let drawn = "{ from = \"panels.incidents\" }";
    let other = "{ from = \"panels.other\" }";
    support::edit(&app, spec, drawn, other)?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "no region draws the panel `incidents`",
            "a region draws the panel `other`, and no `[[panels]]` is called so",
        ],
    )?;
    support::edit(&app, spec, other, drawn)?;
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}
