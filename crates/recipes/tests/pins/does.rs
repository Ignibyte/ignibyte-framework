//! An action whose spec says what it does to the row it is on: the golden of
//! its body, and what is refused of it.

use std::fs;
use std::path::PathBuf;

use crate::support;

/// The golden: the action's, with four actions whose bodies are declared.
fn golden() -> PathBuf {
    support::folder("recipes/action/does")
}

/// An asset sent to be repaired, by who sends it.
const REPAIR: &[&str] = &[
    "make:action",
    "RepairAsset",
    "--about",
    "An asset goes to be repaired, kept by who sends it.",
    "--on",
    "Asset",
    "--access",
    "admin,shift-lead",
    "--write",
    "Asset",
    "--sets",
    "state=in_repair",
    "--sets",
    "keeper=user",
];

/// An asset back in use, kept by no one.
const RETURN: &[&str] = &[
    "make:action",
    "ReturnAsset",
    "--about",
    "An asset is back in use, kept by no one.",
    "--on",
    "Asset",
    "--access",
    "admin,shift-lead",
    "--write",
    "Asset",
    "--sets",
    "state=in_use",
    "--clears",
    "keeper",
];

/// An asset given to a member of the staff the form names.
const ASSIGN: &[&str] = &[
    "make:action",
    "AssignAsset",
    "--about",
    "An asset is given to a member of the staff.",
    "--on",
    "Asset",
    "--access",
    "admin",
    "--write",
    "Asset",
    "--field",
    "to:reference:User",
    "--sets",
    "keeper={to}",
];

/// An asset deleted.
const SCRAP: &[&str] = &[
    "make:action",
    "ScrapAsset",
    "--about",
    "An asset entered by mistake is deleted.",
    "--on",
    "Asset",
    "--access",
    "admin",
    "--write",
    "Asset",
    "--deletes",
];

#[test]
fn an_actions_declared_body_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("does-golden", &support::folder("recipes/action/golden"))?;
    for made in [REPAIR, RETURN, ASSIGN, SCRAP] {
        support::done(&app, made)?;
    }
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// What an action's spec is refused for: what is added to a spec on an asset,
/// and what the refusal says.
const REFUSALS: [(&str, &str); 14] = [
    (
        "[sets]\nshade = \"red\"\n",
        "`sets.shade` is no field of `Asset` it may write",
    ),
    (
        "[sets]\nid = 3\n",
        "`sets.id` is no field of `Asset` it may write",
    ),
    (
        "[sets]\nstate = \"lost\"\n",
        "`sets.state` is `\"lost\"`, which the field cannot be",
    ),
    (
        "[sets]\nname = 3\n",
        "`sets.name` is `3`, which the field cannot be",
    ),
    (
        "[sets]\nname = \"{name}\"\n",
        "`sets.name` is `{name}`, which is no field of its form",
    ),
    (
        "[sets]\nkeeper = \"me\"\n",
        "`sets.keeper` is `\"me\"`, which the field cannot be",
    ),
    (
        "clears = [\"name\"]\n",
        "`clears` names `name`, which is required",
    ),
    (
        "clears = [\"keeper\"]\n[sets]\nkeeper = \"user\"\n",
        "`clears` names `keeper`, which it `sets` too",
    ),
    (
        "deletes = true\nclears = [\"keeper\"]\n",
        "`deletes` the row, so it `sets` and `clears` nothing",
    ),
    (
        "clears = [\"nothing\"]\n",
        "`clears` names `nothing`, no field of `Asset`",
    ),
    (
        "[sets]\nname = \"a {b}\"\n",
        "`sets.name` is `\"a {b}\"`, which the field cannot be",
    ),
    (
        "[sets]\nkeeper = \"{to}\"\n[fields]\nto = { type = \"string\" }\n",
        "a field of its form that the row's cannot hold",
    ),
    (
        "[sets]\nkeeper = \"{to}\"\n[fields]\nto = { type = \"reference\", to = \"User\", on_delete = \"restrict\", optional = true }\n",
        "never",
    ),
    ("[sets]\nname = \"x\"\n", "never"),
];

#[test]
fn an_actions_declared_body_that_cannot_be_is_refused() -> Result<(), String> {
    let app = support::scratch("does-refused", &golden())?;
    let path = "actions/other.action.toml";
    let head = "name = \"Other\"\nabout = \"Another.\"\nlabel = \"Other\"\non = \"Asset\"\naccess = [\"admin\"]\nwrites = [\"Asset\"]\n";
    for (words, says) in REFUSALS {
        fs::write(app.join(path), format!("{head}{words}"))
            .map_err(|error| format!("cannot write {path}: {error}"))?;
        if says == "never" {
            // An optional field of the form into an optional one of the row,
            // and a text into a text, are written.
            support::done(&app, &["regenerate"]).map(|_| ())?;
            continue;
        }
        support::refused(&app, &["regenerate", "--check"], &[says])?;
    }
    let refusals = [
        (
            "name = \"Other\"\nabout = \"Another.\"\nlabel = \"Other\"\non = \"Asset\"\naccess = [\"admin\"]\nwrites = [\"Incident\"]\n[sets]\nstate = \"in_use\"\n",
            "which `writes` does not name",
        ),
        (
            "name = \"Other\"\nabout = \"Another.\"\nlabel = \"Other\"\npath = \"/other\"\naccess = [\"admin\"]\nwrites = [\"Asset\"]\ndeletes = true\n",
            "and it is on none",
        ),
        (
            "name = \"Other\"\nabout = \"Another.\"\nlabel = \"Other\"\non = \"Notice\"\naccess = [\"admin\"]\nwrites = [\"Notice\"]\ndeletes = true\n",
            "`deletes` a row of `Notice`, which `Incident` refer to",
        ),
    ];
    for (text, says) in refusals {
        fs::write(app.join(path), text).map_err(|error| format!("cannot write {path}: {error}"))?;
        support::refused(&app, &["regenerate", "--check"], &[says])?;
    }
    fs::remove_file(app.join(path)).map_err(|error| format!("cannot delete {path}: {error}"))?;
    support::refused(
        &app,
        &[
            "make:action",
            "Other",
            "--about",
            "x",
            "--on",
            "Asset",
            "--write",
            "Asset",
            "--sets",
            "state",
        ],
        &["`--sets state` is `<field>=<value>`"],
    )?;
    // A body written by hand is not written over when its spec says what it does.
    support::edit(
        &app,
        "actions/retire_asset.action.toml",
        "is_destructive = true\n",
        "is_destructive = true\n[sets]\nstate = \"retired\"\n",
    )?;
    support::refused(
        &app,
        &["regenerate"],
        &["`src/actions/retire_asset.rs` is the app's, with no `@generated` line"],
    )
}
