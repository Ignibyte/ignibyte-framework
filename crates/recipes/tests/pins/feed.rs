//! A feed: its golden, the vehicles for sale as JSON and XML, and what is
//! refused of one: an entity whose rows are someone's or that has no
//! `[public]`, a field anyone may not see, and a path the app has.

use std::path::PathBuf;

use crate::support;

/// The golden: the row pages', with a feed of the vehicles for sale.
fn golden() -> PathBuf {
    support::folder("recipes/feed/golden")
}

/// The vehicles for sale, newest price first, filtered by make, as JSON and XML.
const STOCK: &[&str] = &[
    "make:feed",
    "Stock",
    "--about",
    "The vehicles for sale, for the sites that list them.",
    "--entity",
    "Vehicle",
    "--field",
    "make",
    "--field",
    "price",
    "--filter",
    "make",
    "--order",
    "price:desc",
    "--json-path",
    "/api/v1/vehicles",
    "--xml-path",
    "/feeds/vehicles.xml",
    "--per-page",
    "24",
];

#[test]
fn the_feed_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("feed-golden", &support::folder("recipes/page/rows"))?;
    support::done(&app, STOCK)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What `make:feed Other` is refused for: its entity, the rest of what it is
/// given, and what the refusal says.
const REFUSALS: [(&str, &[&str], &str); 14] = [
    (
        "Memo",
        &["--field", "title", "--json-path", "/api/memos"],
        "`Memo` has an `owner`",
    ),
    (
        "Incident",
        &["--field", "title", "--json-path", "/api/incidents"],
        "`Incident` has no `[public]`",
    ),
    (
        "Vehicle",
        &["--field", "cost", "--json-path", "/api/others"],
        "`cost`, which is not in `Vehicle`'s `[public]`",
    ),
    (
        "Vehicle",
        &["--field", "slug", "--json-path", "/api/others"],
        "`slug`, which is not in `Vehicle`'s `[public]`",
    ),
    ("Vehicle", &["--field", "make"], "neither `json` nor `xml`"),
    (
        "Vehicle",
        &["--field", "make", "--json-path", "/vehicles"],
        "`/vehicles` is a path the app answers at already",
    ),
    (
        "Vehicle",
        &["--field", "make", "--json-path", "/api/v1/vehicles"],
        "`/api/v1/vehicles` is a path the app answers at already",
    ),
    (
        "Vehicle",
        &["--field", "make", "--json-path", "/Api"],
        "`json = \"/Api\"` is no path",
    ),
    (
        "Vehicle",
        &[
            "--field",
            "make",
            "--filter",
            "price",
            "--json-path",
            "/api/others",
        ],
        "`filters` names `price`, which is not in `fields`",
    ),
    (
        "Vehicle",
        &[
            "--field",
            "price",
            "--filter",
            "price",
            "--json-path",
            "/api/others",
        ],
        "a filter is a `string`, a number, a `bool` or an `enum`",
    ),
    (
        "Vehicle",
        &[
            "--field",
            "make",
            "--order",
            "slug",
            "--json-path",
            "/api/others",
        ],
        "`order` is by `slug`, which is not in `fields`",
    ),
    (
        "Vehicle",
        &[
            "--field",
            "make",
            "--when",
            "make:x",
            "--json-path",
            "/api/others",
        ],
        "`when` is `make`, which is no `enum`",
    ),
    (
        "Vehicle",
        &[
            "--field",
            "make",
            "--when",
            "status:gone",
            "--json-path",
            "/api/others",
        ],
        "`is` names `gone`, which is no value of `status`",
    ),
    (
        "Vehicle",
        &[
            "--field",
            "make",
            "--per-page",
            "0",
            "--json-path",
            "/api/others",
        ],
        "`per_page = 0` is not 1 to 100",
    ),
];

/// A note of a user's own, whose rows no feed may give.
const MEMO: &[&str] = &[
    "make:entity",
    "Memo",
    "--field",
    "title:string:80",
    "--field",
    "owner:reference:User",
    "--owner",
    "owner",
    "--about",
    "A note of a user's own.",
    "--at",
    "2026_12_19_100000",
];

#[test]
fn a_feed_that_would_give_what_anyone_may_not_see_is_refused() -> Result<(), String> {
    let app = support::scratch("feed-refused", &golden())?;
    support::done(&app, MEMO)?;
    for (entity, rest, says) in REFUSALS {
        let mut arguments = vec![
            "make:feed",
            "Other",
            "--about",
            "Another feed.",
            "--entity",
            entity,
        ];
        arguments.extend(rest);
        support::refused(&app, &arguments, &[says])?;
    }
    Ok(())
}
