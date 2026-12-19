//! A field of files: its golden, a vehicle's photos and its manual on a shared
//! entity and a receipt's scan on an owned one, and what is refused of one.

use std::path::PathBuf;

use crate::support;

/// The golden: the role recipe's, with vehicles and receipts and their cruds.
fn golden() -> PathBuf {
    support::folder("recipes/crud/files")
}

/// A vehicle: its photos, up to twelve images of at most 8 MB, which admins
/// alone add and remove of those who write a vehicle, and its manual.
const VEHICLE: &[&str] = &[
    "make:entity",
    "Vehicle",
    "--field",
    "name:string:80",
    "--field",
    "photos:files:jpg,png,webp:largest(8mb):most(12):write(admin)",
    "--field",
    "manual:file:pdf:largest(20mb)",
    "--read",
    "user",
    "--write",
    "admin,shift-lead",
    "--delete",
    "admin",
    "--about",
    "A vehicle on the lot.",
    "--at",
    "2026_12_18_110000",
];

/// A receipt a user keeps, with its scan.
const RECEIPT: &[&str] = &[
    "make:entity",
    "Receipt",
    "--field",
    "shop:string:80",
    "--field",
    "scan:file:pdf,png:largest(500kb)",
    "--field",
    "owner:reference:User",
    "--owner",
    "owner",
    "--about",
    "A receipt of the user's.",
    "--at",
    "2026_12_18_110100",
];

#[test]
fn a_crud_that_keeps_files_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("file-golden", &support::folder("recipes/role/golden"))?;
    support::done(&app, VEHICLE)?;
    support::done(&app, RECEIPT)?;
    support::done(&app, &["make:crud", "Vehicle"])?;
    support::done(&app, &["make:crud", "Receipt"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// `make:entity Other` with the one field `field`, besides its name.
fn other(field: &'static str) -> Vec<&'static str> {
    vec![
        "make:entity",
        "Other",
        "--field",
        "name:string:40",
        "--field",
        field,
    ]
}

#[test]
fn a_field_of_files_the_recipes_cannot_keep_is_refused() -> Result<(), String> {
    let app = support::scratch("file-refused", &golden())?;
    let refusals: [(&str, &str); 10] = [
        (
            "scan:file:exe:largest(1mb)",
            "has the kind `exe`, which is not one of",
        ),
        (
            "scan:file:pdf:largest(0kb)",
            "which is not from `1kb` to `100mb`",
        ),
        ("scan:file:pdf", "which needs `largest`"),
        ("scan:files:pdf:largest(1mb)", "which needs `most`"),
        ("scan:files:pdf:largest(1mb):most(0)", "has `most = 0`"),
        (
            "scan:file:pdf:largest(1mb):most(2)",
            "`most` belongs to a files",
        ),
        (
            "scan:file:pdf:largest(1mb):optional",
            "is optional: a row may have none already",
        ),
        (
            "scan:string:40:largest(1mb)",
            "`largest` belongs to a file or files",
        ),
        (
            "scan:string:40:write(admin)",
            "says who may `write` it, which is a file's",
        ),
        (
            "scan:file:pdf:largest(1mb):write(admin)",
            "which is for an entity with an `[access]`",
        ),
    ];
    for (field, reason) in refusals {
        support::refused(&app, &other(field), &[reason])?;
    }
    support::refused(
        &app,
        &[
            "make:form",
            "Upload",
            "--field",
            "scan:file:pdf:largest(1mb)",
        ],
        &["a file is added on a crud's row page"],
    )?;
    support::refused(
        &app,
        &[
            "make:entity",
            "Other",
            "--field",
            "scan:file:pdf:largest(1mb):write(admin,shift-lead)",
            "--read",
            "user",
            "--write",
            "admin",
        ],
        &["has `write = [\"admin\", \"shift-lead\"]`, and `access.write` is"],
    )
}

#[test]
fn a_field_of_files_is_in_no_public_part_index_or_list() -> Result<(), String> {
    let spec = "entities/vehicle.entity.toml";
    let last = "manual = { type = \"file\", kinds = [\"pdf\"], largest = \"20mb\" }";
    let cases: [(&str, &str); 3] = [
        (
            "\n\n[public]\nfields = [\"name\", \"photos\"]",
            "its `[public]` names `photos`, a files",
        ),
        (
            "\n\n[[index]]\nfields = [\"manual\"]\nunique = false",
            "an index names `manual`, which holds files",
        ),
        (
            "\n\n[list]\ncolumns = [\"name\", \"photos\"]",
            "whose files are shown on the row's own page",
        ),
    ];
    for (added, reason) in cases {
        let app = support::scratch("file-placed", &golden())?;
        support::edit(&app, spec, last, &format!("{last}{added}"))?;
        support::refused(&app, &["regenerate"], &[reason])?;
    }
    Ok(())
}

#[test]
fn a_modules_crud_keeps_no_file() -> Result<(), String> {
    let app = support::scratch("file-module", &support::folder("recipes/module/golden"))?;
    support::done(
        &app,
        &[
            "make:entity",
            "Cover",
            "--module",
            "library",
            "--field",
            "image:file:png:largest(1mb)",
            "--field",
            "owner:reference:User",
            "--owner",
            "owner",
        ],
    )?;
    support::refused(
        &app,
        &["make:crud", "Cover"],
        &["field `image` is a `file`, which a crud cannot take: a module's crud keeps no file"],
    )
}
