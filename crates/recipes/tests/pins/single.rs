//! An entity with one row alone: its golden, a crud of a page and a form, and
//! what is refused of it.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the role golden's, with a shop's settings and their crud.
fn golden() -> PathBuf {
    support::folder("recipes/crud/single")
}

/// The shop's settings, which every signed-in user reads and admins write.
const SHOP: &[&str] = &[
    "make:entity",
    "Shop",
    "--single",
    "--read",
    "user",
    "--write",
    "admin",
    "--about",
    "The shop's own settings.",
    "--field",
    "name:string:80=The Shop",
    "--field",
    "currency:enum:usd,eur=usd",
    "--field",
    "opens:string:40:optional",
    "--at",
    "2026_12_23_100000",
];

#[test]
fn the_single_entity_and_its_crud_match_their_golden() -> Result<(), String> {
    let app = support::scratch("single-golden", &support::folder("recipes/role/golden"))?;
    support::done(&app, SHOP)?;
    support::done(&app, &["make:crud", "Shop"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What `make:entity Other --single` is refused for: the rest of its arguments,
/// and what the refusal says.
const REFUSALS: [(&[&str], &str); 4] = [
    (
        &["--field", "name:string=Other"],
        "`single` is for one row of the business's: it has an `[access]` and no `owner`",
    ),
    (
        &["--read", "user", "--field", "name:string"],
        "field `name` is required with no `default`",
    ),
    (
        &[
            "--read",
            "user",
            "--field",
            "name:string=Other",
            "--field",
            "logo:file:png",
        ],
        "field `logo` keeps files",
    ),
    (
        &[
            "--owner",
            "user",
            "--field",
            "user:reference:User",
            "--field",
            "name:string=Other",
        ],
        "`single` is for one row of the business's",
    ),
];

#[test]
fn an_entity_that_cannot_have_one_row_alone_is_refused() -> Result<(), String> {
    let app = support::scratch("single-refused", &golden())?;
    for (rest, says) in REFUSALS {
        let mut arguments = vec!["make:entity", "Other", "--single"];
        arguments.extend(rest);
        support::refused(&app, &arguments, &[says])?;
    }
    // `single` taken from a table that has its row.
    let path = "entities/shop.entity.toml";
    let text = fs::read_to_string(app.join(path))
        .map_err(|error| format!("cannot read {path}: {error}"))?;
    fs::write(app.join(path), text.replace("single = true\n", ""))
        .map_err(|error| format!("{path}: {error}"))?;
    support::refused(
        &app,
        &["regenerate"],
        &["`single` is `false`, and its snapshot's is `true`"],
    )
}
