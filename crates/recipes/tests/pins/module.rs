//! The `module` recipe: its golden, with an entity and its crud inside the
//! module, its refusals, and the boundary `make:entity` keeps. The fixture
//! is the manifest the app recipe leaves, which the seed has none of.

use std::path::PathBuf;

use crate::golden;
use crate::support;

/// `make:entity` for `Book`, in the module.
const BOOK: &[&str] = &[
    "make:entity",
    "Book",
    "--module",
    "library",
    "--field",
    "title:string:120",
    "--field",
    "author:string:120",
    "--field",
    "status:enum:unread,reading,read=unread",
    "--field",
    "owner:reference:User",
    "--owner",
    "owner",
    "--about",
    "A book a user owns.",
    "--at",
    "2026_12_14_140000",
];

/// `make:entity` for `Loan`, beside `Book`: a reference inside the module,
/// and moments.
const LOAN: &[&str] = &[
    "make:entity",
    "Loan",
    "--module",
    "library",
    "--field",
    "borrower:string:120",
    "--field",
    "book:reference:Book:search",
    "--field",
    "due_at:datetime",
    "--field",
    "returned_at:datetime:optional",
    "--field",
    "owner:reference:User",
    "--owner",
    "owner",
    "--about",
    "A book a user lent, and to whom.",
    "--at",
    "2026_12_14_140100",
];

/// An app with the shell, an entity of its own, and the module `Library`
/// with `Book`, `Loan` and their cruds.
fn golden() -> PathBuf {
    support::folder("recipes/module/golden")
}

/// A fresh app with the shell, `Note` and the module `Library`.
fn made(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &support::seed())?;
    support::copy(&support::folder("tests/pins/fixtures/module"), &app)?;
    support::done(&app, &["make:shell"])?;
    support::done(&app, golden::NOTE)?;
    support::done(&app, &["make:module", "Library"])?;
    support::done(&app, &["regenerate", "--check"])?;
    Ok(app)
}

#[test]
fn the_module_recipe_matches_its_golden() -> Result<(), String> {
    let app = made("module-golden")?;
    support::done(&app, BOOK)?;
    support::done(&app, &["make:crud", "Book"])?;
    support::done(&app, LOAN)?;
    support::done(&app, &["make:crud", "Loan"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn make_module_refuses_a_name_it_cannot_give_a_crate() -> Result<(), String> {
    let app = support::scratch("module-names", &golden())?;
    for name in ["library", "App", "Laravel", "Match", "Li-brary"] {
        support::refused(
            &app,
            &["make:module", "--", name],
            &["is not a module's name"],
        )?;
    }
    support::refused(
        &app,
        &["make:module", "Library"],
        &["`modules/library` exists"],
    )?;
    support::refused(
        &app,
        &["make:module", "Serde"],
        &["`Cargo.toml` already names a crate `serde`"],
    )
}

#[test]
fn a_reference_across_a_modules_boundary_is_refused() -> Result<(), String> {
    let app = support::scratch("module-boundary", &golden())?;
    let refused = |arguments: &[&str], reasons: &[&str]| {
        let mut all = vec!["make:entity", "Shelf"];
        all.extend(arguments);
        support::refused(&app, &all, reasons)
    };
    refused(
        &["--module", "library", "--field", "note:reference:Note"],
        &[
            "references `Note`, which is the app's",
            "the module `library`'s",
        ],
    )?;
    refused(
        &["--module", "library", "--field", "reader:reference:User"],
        &["references `User`, which is the app's"],
    )?;
    refused(
        &["--field", "book:reference:Book"],
        &["references `Book`, which is the module `library`'s"],
    )?;
    refused(
        &["--module", "shop", "--field", "day:date"],
        &["no module `shop`", "ignibyte make:module Shop"],
    )?;
    // Inside the module it is the module's to make.
    support::done(
        &app,
        &[
            "make:entity",
            "Shelf",
            "--module",
            "library",
            "--field",
            "book:reference:Book",
        ],
    )
    .map(|_| ())
}

#[test]
fn no_two_entities_of_an_app_share_a_name_or_a_table() -> Result<(), String> {
    let app = support::scratch("module-clash", &golden())?;
    support::refused(
        &app,
        &[
            "make:entity",
            "Note",
            "--module",
            "library",
            "--table",
            "scribbles",
            "--field",
            "day:date",
        ],
        &["`name` is `Note`, which is entities/note.entity.toml's"],
    )?;
    support::refused(
        &app,
        &[
            "make:entity",
            "Tome",
            "--table",
            "books",
            "--field",
            "day:date",
        ],
        &["`table` is `books`, which is modules/library/entities/book.entity.toml's"],
    )
}

#[test]
fn a_modules_changed_spec_is_altered_in_the_module() -> Result<(), String> {
    let app = support::scratch("module-alter", &golden())?;
    support::edit(
        &app,
        "modules/library/entities/book.entity.toml",
        "[fields]\n",
        "[fields]\npages = { type = \"int\", default = 0 }\n",
    )?;
    let run = support::run(&app, &["regenerate", "--check"])?;
    let named = "changed modules/library/entities/book.entity.toml";
    if run.code != Some(1) || !(run.stdout.contains(named) || run.stderr.contains(named)) {
        return Err(format!("the check did not name the spec: {}", run.stderr));
    }
    support::done(&app, &["regenerate", "--at", "2026_12_14_150000"])?;
    let written = support::tree(&app)?;
    let alter = "modules/library/database/migrations/2026_12_14_150000_alter_books_table.rs";
    if !written.contains_key(alter) {
        return Err(format!("no {alter}"));
    }
    support::done(&app, &["regenerate", "--check"]).map(|_| ())
}
