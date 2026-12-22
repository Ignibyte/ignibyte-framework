//! The `block` recipe: the golden of an app whose blocks stand on the
//! shell's pages and one of its own, what a block is refused for, and what becomes
//! of the pages when one is made, moved or taken away.

use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The golden: the role's, with a block for two roles on two pages, and one
/// for anyone on every page but the sign-in's.
fn golden() -> PathBuf {
    support::folder("recipes/block/golden")
}

/// A block for some roles, beside the account and one page.
const OPEN: &[&str] = &[
    "make:block",
    "OpenIncidents",
    "--about",
    "The incidents nobody has closed yet.",
    "--region",
    "aside",
    "--on",
    "/account",
    "--on",
    "/upkeep",
    "--access",
    "admin,shift-lead",
    "--load",
    "visible",
    "--height",
    "120",
    "--refresh",
    "30s",
];

/// A block for anyone, before what each page has.
const HOURS: &[&str] = &[
    "make:block",
    "OpeningHours",
    "--about",
    "When the place is open.",
    "--region",
    "main",
    "--on",
    "*",
    "--except",
    "/sign-in",
    "--access",
    "anyone",
    "--weight",
    "-10",
];

/// `OPEN` as another block, with `changes` in place of some of its words.
fn other(changes: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    OPEN.iter()
        .map(|word| match changes.iter().find(|(from, _)| from == word) {
            Some((_, to)) => to,
            None if *word == "OpenIncidents" => "Others",
            None => word,
        })
        .collect()
}

/// The text of the file `path` of `app`.
fn read(app: &Path, path: &str) -> Result<String, String> {
    std::fs::read_to_string(app.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

#[test]
fn the_block_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("block-golden", &support::folder("recipes/role/golden"))?;
    // The role's golden may be a moment behind, as `just goldens` writes this
    // one first.
    support::done(&app, &["regenerate"])?;
    support::done(&app, OPEN)?;
    support::done(&app, HOURS)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_block_that_cannot_stand_is_refused() -> Result<(), String> {
    let app = support::scratch("block-refused", &golden())?;
    for (changes, wanted) in [
        (
            [("/upkeep", "/no-such"), ("", "")],
            "`/no-such` matches no page of the app; its pages are at `/`",
        ),
        ([("/upkeep", "upkeep"), ("", "")], "`upkeep` is no page's"),
        (
            [("/upkeep", "/up*"), ("", "")],
            "a path that ends in `/*`, or `*`",
        ),
        (
            [("aside", "sidebar"), ("", "")],
            "puts its block in `sidebar`, and the layout `App` of this page lets a page fill \
             `main`, `actions`, `aside`",
        ),
        (
            [("admin,shift-lead", "boss"), ("", "")],
            "`access` names `boss`, which is no role of the app",
        ),
        (
            [("OpenIncidents", "Core"), ("", "")],
            "`Core` names a file that is not the block's",
        ),
        (
            [("visible", "later"), ("", "")],
            "`--load later` is neither `after` nor `visible`",
        ),
        (
            [("120", "4"), ("", "")],
            "`height = 4` is not 16 to 2000 pixels",
        ),
        (
            [("30s", "1s"), ("", "")],
            "`refresh = \"1s\"` is not 5s to 3600s",
        ),
        (
            [("30s", "half a minute"), ("", "")],
            "`refresh = \"half a minute\"` is not 5s to 3600s",
        ),
    ] {
        support::refused(&app, &other(&changes), &[wanted])?;
    }
    let untimed = |left: &[&str]| -> Vec<&str> {
        let skipped = |at: usize| {
            let option = |nth: Option<usize>| nth.and_then(|nth| OPEN.get(nth));
            [option(Some(at)), option(at.checked_sub(1))]
                .iter()
                .flatten()
                .any(|word| left.contains(word))
        };
        let kept = OPEN.iter().enumerate().filter(|(at, _)| !skipped(*at));
        kept.map(|(_, word)| {
            if *word == "OpenIncidents" {
                "Others"
            } else {
                word
            }
        })
        .collect()
    };
    support::refused(
        &app,
        &untimed(&["--height"]),
        &["`load = \"visible\"` needs a `height`"],
    )?;
    support::refused(
        &app,
        &untimed(&["--load"]),
        &["`height` is held for a block with a `load`, and it has none"],
    )?;
    support::refused(&app, OPEN, &["`blocks/open_incidents.block.toml` exists"])?;
    let bare = support::scratch("block-shell", &support::seed())?;
    support::refused(&bare, HOURS, &["the app has no shell"])
}

#[test]
fn a_page_made_later_has_the_blocks_that_match_it() -> Result<(), String> {
    let app = support::scratch("block-later", &golden())?;
    support::done(&app, &["make:page", "Rota"])?;
    let page = read(&app, "resources/views/pages/rota.html")?;
    if page.contains("opening_hours_block(blocks.opening_hours)")
        && !page.contains("open_incidents")
    {
        Ok(())
    } else {
        Err(format!(
            "a page has not the one block that matches it:\n{page}"
        ))
    }
}

/// The templates under `resources/views/pages/` that draw the block `name`, in order.
fn drawing(app: &Path, name: &str) -> Result<Vec<String>, String> {
    let folder = app.join("resources/views/pages");
    let call = format!("blocks.{name} is defined");
    let found = support::tree(&folder)?
        .into_iter()
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(&call))
        .map(|(path, _)| path);
    Ok(found.collect())
}

/// A block placed on a page by its route or by its spec's path stands on it in the
/// template and on the server alike, whose routes are what `src/blocks/mod.rs` holds.
#[test]
fn a_block_stands_by_either_name_of_a_page() -> Result<(), String> {
    /// The patterns given, those the server compares, and the pages drawn with the block.
    type Placed<'case> = (&'case [&'case str], &'case str, &'case [&'case str]);
    let by_either = ["bill.html", "car.html", "showroom.html"];
    let under = ["bill.html", "vehicles/edit.html"];
    let cases: [Placed<'_>; 6] = [
        (
            &[
                "--on",
                "/vehicles/{id}/bill",
                "--on",
                "/cars/{slug}",
                "--on",
                "/showroom/{id}",
            ],
            "&[\"/vehicles/{id}/bill\", \"/cars/{slug}\", \"/showroom/{id}\"], &[]",
            &by_either,
        ),
        (
            &[
                "--on",
                "/vehicles/{vehicle}/bill",
                "--on",
                "/cars/{vehicle:slug}",
                "--on",
                "/showroom/{vehicle}",
            ],
            "&[\"/vehicles/{id}/bill\", \"/cars/{slug}\", \"/showroom/{id}\"], &[]",
            &by_either,
        ),
        (
            &["--on", "/vehicles/{vehicle}/*"],
            "&[\"/vehicles/{id}/*\"], &[]",
            &under,
        ),
        (
            &["--on", "/vehicles/{id}/*"],
            "&[\"/vehicles/{id}/*\"], &[]",
            &under,
        ),
        (
            &[
                "--on",
                "/lot",
                "--on",
                "/cars/*",
                "--except",
                "/cars/{vehicle:slug}",
            ],
            "&[\"/lot\", \"/cars/*\"], &[\"/cars/{slug}\"]",
            &["lot.html"],
        ),
        (
            &[
                "--on",
                "/lot",
                "--on",
                "/cars/*",
                "--except",
                "/cars/{slug}",
            ],
            "&[\"/lot\", \"/cars/*\"], &[\"/cars/{slug}\"]",
            &["lot.html"],
        ),
    ];
    let mut faults = Vec::new();
    for (patterns, routes, pages) in cases {
        let app = support::scratch("block-either", &support::folder("recipes/page/rows"))?;
        let mut arguments = vec![
            "make:block",
            "Seen",
            "--about",
            "Seen.",
            "--region",
            "main",
            "--access",
            "anyone",
        ];
        arguments.extend(patterns);
        let run = support::run(&app, &arguments)?;
        if run.code != Some(0) {
            faults.push(format!("{patterns:?} is refused: {}", run.stderr));
            continue;
        }
        support::done(&app, &["regenerate", "--check"])?;
        let drawn = drawing(&app, "seen")?;
        if drawn != pages {
            faults.push(format!(
                "{patterns:?} is drawn on {drawn:?}, not on {pages:?}"
            ));
        }
        // The generated file is laid out by rustfmt, which may break its lines.
        let words = |text: &str| {
            text.split_whitespace()
                .collect::<String>()
                .replace(",]", "]")
        };
        if !words(&read(&app, "src/blocks/mod.rs")?).contains(&words(routes)) {
            faults.push(format!("{patterns:?} is not read on `{routes}`"));
        }
        let spec = read(&app, "blocks/seen.block.toml")?;
        let given = patterns.iter().filter(|word| word.starts_with('/'));
        for word in given {
            if !spec.contains(&format!("\"{word}\"")) {
                faults.push(format!(
                    "the spec has not `{word}` as it was given:\n{spec}"
                ));
            }
        }
    }
    let app = support::scratch("block-neither", &support::folder("recipes/page/rows"))?;
    for unknown in ["/cars/{nobody}", "/cars/{vehicle}", "/vehicles/{vehicle}"] {
        support::refused(
            &app,
            &[
                "make:block",
                "Seen",
                "--about",
                "Seen.",
                "--region",
                "main",
                "--on",
                unknown,
            ],
            &[&format!("`{unknown}` matches no page of the app")],
        )?;
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n"))
    }
}

#[test]
fn a_pages_own_spec_names_no_block() -> Result<(), String> {
    let app = support::scratch("block-named", &golden())?;
    let spec = "pages/upkeep.page.toml";
    let text = read(&app, spec)?;
    let named = format!("{text}\n[[regions.main]]\ncomponent = \"OpenIncidentsBlock\"\n");
    std::fs::write(app.join(spec), named).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate"],
        &["`OpenIncidentsBlock` is the block of blocks/open_incidents.block.toml"],
    )
}

#[test]
fn an_app_with_no_part_has_no_code_for_one() -> Result<(), String> {
    let app = support::scratch("block-plain", &support::folder("recipes/role/golden"))?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, HOURS)?;
    for path in [
        "resources/views/components/parts",
        "resources/views/page/answer.html",
        "src/blocks/parts.rs",
    ] {
        if app.join(path).exists() {
            return Err(format!("{path} is there, and no block is a part"));
        }
    }
    for path in ["src/blocks/mod.rs", "src/page/draw.rs"] {
        let text = read(&app, path)?;
        if text.contains("is_parts") {
            return Err(format!("{path} reads parts, and no block is one:\n{text}"));
        }
    }
    Ok(())
}

#[test]
fn a_block_taken_away_leaves_no_page_with_it() -> Result<(), String> {
    let app = support::scratch("block-gone", &golden())?;
    for (name, file) in [
        ("open_incidents", "open-incidents"),
        ("opening_hours", "opening-hours"),
    ] {
        for path in [
            format!("blocks/{name}.block.toml"),
            format!("src/blocks/{name}.rs"),
            format!("resources/views/components/blocks/{file}.html"),
        ] {
            std::fs::remove_file(app.join(&path)).map_err(|error| format!("{path}: {error}"))?;
        }
    }
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    let page = read(&app, "resources/views/pages/upkeep.html")?;
    if page.contains("_block") || page.contains("_part") {
        Err(format!("a page has a block that is gone:\n{page}"))
    } else {
        Ok(())
    }
}
