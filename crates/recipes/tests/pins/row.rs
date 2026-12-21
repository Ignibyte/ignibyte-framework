//! A page about one row: its golden, a vehicle's page for anyone by its slug and
//! by its id, with the photos anyone may see, the vehicles for anyone, a bill to
//! print for admins by its id, and what is refused of a parameter, of an
//! entity's `[public]` and of who may open such a page or list.

use std::path::PathBuf;

use crate::support;

/// The golden: the role recipe's, with vehicles, their crud and the two pages.
fn golden() -> PathBuf {
    support::folder("recipes/page/rows")
}

/// A vehicle for sale: a slug its page is found by, a price and a cost only
/// admins see, whether it is still for sale, and its photos.
const VEHICLE: &[&str] = &[
    "make:entity",
    "Vehicle",
    "--field",
    "slug:string:80",
    "--field",
    "make:string:40",
    "--field",
    "price:decimal:10,2",
    "--field",
    "cost:decimal:10,2:optional:read(admin)",
    "--field",
    "status:enum:available,held,sold=available",
    "--field",
    "photos:files:jpg,png:largest(2mb):most(4)",
    "--read",
    "user",
    "--write",
    "admin",
    "--delete",
    "admin",
    "--unique",
    "slug",
    "--about",
    "A vehicle on the lot.",
    "--at",
    "2026_12_18_100000",
];

/// What anyone may see of a vehicle, and of which.
const PUBLIC: &str = "\n[public]\nfields = [\"make\", \"price\", \"photos\"]\nwhen = \"status\"\nis = [\"available\"]\n";

/// The page of a vehicle for anyone, by its slug, called by its make.
const CAR: &[&str] = &[
    "make:page",
    "Car",
    "--path",
    "/cars/{vehicle:slug}",
    "--access",
    "anyone",
    "--called",
    "A {make}",
];

/// The page of a vehicle for anyone, by its id, under which a list's rows open.
const SHOWROOM: &[&str] = &[
    "make:page",
    "Showroom",
    "--path",
    "/showroom/{vehicle}",
    "--access",
    "anyone",
];

/// The vehicles for sale, for anyone, by make and price, where a guest who
/// opens `/` is sent.
const LOT: &[&str] = &[
    "make:list",
    "Lot",
    "--entity",
    "Vehicle",
    "--access",
    "anyone",
    "--for-guests",
    "--column",
    "make",
    "--column",
    "price",
    "--filter",
    "make",
    "--filter",
    "price",
    "--sort",
    "price",
];

/// A vehicle's bill, to print, for admins, by its id.
const BILL: &[&str] = &[
    "make:page",
    "Bill",
    "--path",
    "/vehicles/{vehicle}/bill",
    "--layout",
    "Print",
    "--access",
    "admin",
];

/// A sale of a vehicle, which only an action would write, so it has no crud: its
/// price, a profit only admins see, and its day.
const SALE: &[&str] = &[
    "make:entity",
    "Sale",
    "--field",
    "vehicle:reference:Vehicle",
    "--field",
    "price:decimal:10,2",
    "--field",
    "profit:decimal:10,2:optional:read(admin)",
    "--field",
    "sold_on:date",
    "--read",
    "user",
    "--write",
    "admin",
    "--delete",
    "admin",
    "--about",
    "A vehicle sold.",
    "--at",
    "2026_12_18_100100",
];

/// A sale's receipt, to print, for any signed-in user: what it shows, of the sale
/// and of its vehicle, under labels of its own, and never the profit.
const RECEIPT: &[&str] = &[
    "make:page",
    "Receipt",
    "--path",
    "/sales/{sale}/receipt",
    "--layout",
    "Print",
    "--show",
    "sold_on=Sold on",
    "--show",
    "price=Price paid",
    "--show",
    "vehicle.make",
    "--show",
    "vehicle.price=List price",
    "--called",
    "{vehicle.make}, sold on {sold_on}",
];

/// What a visitor asks about a vehicle, which only an action writes.
const LEAD: &[&str] = &[
    "make:entity",
    "Lead",
    "--field",
    "vehicle:reference:Vehicle",
    "--field",
    "email:string:120:email",
    "--read",
    "admin",
    "--write",
    "admin",
    "--delete",
    "admin",
    "--about",
    "A visitor's question about a vehicle.",
    "--at",
    "2026_12_18_100200",
];

/// A visitor's question about a vehicle on its page for anyone, while it is one.
const ASK: &[&str] = &[
    "make:action",
    "AskAboutVehicle",
    "--about",
    "A visitor asks about a vehicle.",
    "--on",
    "Vehicle",
    "--access",
    "anyone",
    "--write",
    "Lead",
    "--field",
    "email:string:120:email",
    "--done",
    "Thank you. We will be in touch.",
    "--at",
    "2026_12_18_100300",
];

#[test]
fn a_page_about_a_row_matches_its_golden() -> Result<(), String> {
    let app = support::scratch("row-golden", &support::folder("recipes/role/golden"))?;
    support::done(&app, VEHICLE)?;
    let spec = "entities/vehicle.entity.toml";
    support::edit(&app, spec, "\n[[index]]", &format!("{PUBLIC}\n[[index]]"))?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["make:crud", "Vehicle"])?;
    support::done(&app, CAR)?;
    // A vehicle's page, and its errors, lead home to the lot.
    let car = "pages/car.page.toml";
    support::edit(
        &app,
        car,
        "\n[[regions.main]]",
        "\n[frame]\nhome = \"/lot\"\n\n[[regions.main]]",
    )?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, SHOWROOM)?;
    support::done(&app, LOT)?;
    support::done(&app, BILL)?;
    support::done(&app, SALE)?;
    support::done(&app, RECEIPT)?;
    support::done(&app, LEAD)?;
    support::done(&app, ASK)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn an_action_for_anyone_needs_a_public_row_and_its_page() -> Result<(), String> {
    let app = support::scratch("row-ask", &golden())?;
    let on = |entity: &'static str| {
        ASK.iter()
            .map(|word| match *word {
                "AskAboutVehicle" => "Other",
                "Vehicle" => entity,
                word => word,
            })
            .filter(|word| *word != "--at" && *word != "2026_12_18_100300")
            .collect::<Vec<&str>>()
    };
    support::refused(
        &app,
        &on("Sale"),
        &["it is for anyone, and `Sale` has no `[public]`, whose rows alone anyone may see"],
    )?;
    let page = app.join("pages/showroom.page.toml");
    std::fs::remove_file(&page).map_err(|error| format!("{}: {error}", page.display()))?;
    support::refused(
        &app,
        &on("Vehicle"),
        &["it is for anyone on a row of `Vehicle`, which has no page for anyone by its id"],
    )
}

/// `make:page Other` at `path`, for `access`.
fn other(path: &'static str, access: &'static str) -> Vec<&'static str> {
    vec!["make:page", "Other", "--path", path, "--access", access]
}

#[test]
fn a_page_whose_row_cannot_be_found_or_tells_too_much_is_refused() -> Result<(), String> {
    let app = support::scratch("row-refused", &golden())?;
    let refusals: [(&str, &str, &str); 9] = [
        (
            "/others/{car}",
            "user",
            "the path's `{car}` names no entity",
        ),
        (
            "/others/{vehicle:make}",
            "user",
            "a row is found by `make`, which is no required `string`",
        ),
        (
            "/others/{vehicle:cost}",
            "admin",
            "a row is found by `cost`",
        ),
        (
            "/others/{vehicle}/{notice}",
            "user",
            "one parameter at most",
        ),
        ("/others/{Vehicle}", "user", "is not one a page has"),
        (
            "/vehicles/{vehicle:slug}/other",
            "user",
            "there a row's page is `/vehicles/{vehicle}/<word>`, by its id",
        ),
        ("/vehicles/{vehicle}/edit", "user", "the word is not `edit`"),
        ("/others/{notice}", "anyone", "`Notice` has no `[public]`"),
        ("/others/{incident}", "user", "who may read `Incident` is"),
    ];
    for (path, access, reason) in refusals {
        support::refused(&app, &other(path, access), &[reason])?;
    }
    support::refused(
        &app,
        &[
            "make:page",
            "Other",
            "--path",
            "/others/{vehicle}",
            "--access",
            "anyone",
            "--layout",
            "Focus",
        ],
        &["a row's page for anyone stands in the layout `Public` or `Print`"],
    )?;
    support::done(
        &app,
        &[
            "make:entity",
            "Spare",
            "--field",
            "name:string:40",
            "--read",
            "user",
            "--write",
            "admin",
            "--delete",
            "admin",
        ],
    )?;
    support::refused(
        &app,
        &["make:page", "Other", "--path", "/others/{spare}"],
        &["`Spare` has no crud"],
    )
}

#[test]
fn a_public_part_that_would_tell_too_much_is_refused() -> Result<(), String> {
    let spec = "entities/vehicle.entity.toml";
    let cases: [(&str, &str); 5] = [
        (
            "fields = [\"make\", \"price\", \"photos\"]",
            "its `[public]` names `cost`, which is for some roles alone",
        ),
        ("when = \"status\"", "is no `enum` of the entity"),
        ("is = [\"available\"]", "which is none of its `values`"),
        (
            "fields = [\"make\", \"price\", \"photos\"]",
            "names `make` twice",
        ),
        ("when = \"status\"", "has `is`, and no `when`"),
    ];
    let edits: [&str; 5] = [
        "fields = [\"make\", \"price\", \"cost\"]",
        "when = \"make\"",
        "is = [\"gone\"]",
        "fields = [\"make\", \"make\"]",
        "",
    ];
    for ((from, reason), to) in cases.into_iter().zip(edits) {
        let app = support::scratch("row-public", &golden())?;
        support::edit(&app, spec, from, to)?;
        support::refused(&app, &["regenerate"], &[reason])?;
    }
    Ok(())
}

/// `make:list Other` of vehicles for anyone, with `more`.
fn listed(more: &[&'static str]) -> Vec<&'static str> {
    let mut out = vec![
        "make:list",
        "Other",
        "--entity",
        "Vehicle",
        "--access",
        "anyone",
        "--column",
        "make",
    ];
    out.extend(more);
    out
}

#[test]
fn a_list_or_feed_for_anyone_that_would_tell_too_much_is_refused() -> Result<(), String> {
    let app = support::scratch("row-anyone", &golden())?;
    let not = "is not in `Vehicle`'s `[public]`";
    let refusals: [(&[&str], String); 5] = [
        (&["--column", "slug"], format!("`slug` {not}")),
        (&["--search", "slug"], format!("`slug` {not}")),
        (&["--filter", "status"], format!("`status` {not}")),
        (&["--order", "slug"], format!("`slug` {not}")),
        (
            &["--total", "sum:price", "--column", "cost"],
            format!("`cost` {not}"),
        ),
    ];
    for (more, reason) in refusals {
        support::refused(&app, &listed(more), &[reason.as_str()])?;
    }
    support::refused(
        &app,
        &[
            "make:list",
            "Other",
            "--entity",
            "Sale",
            "--access",
            "anyone",
            "--column",
            "price",
        ],
        &["`Sale` has no `[public]`"],
    )?;
    support::refused(
        &app,
        &[
            "make:feed",
            "Other",
            "--about",
            "The vehicles.",
            "--entity",
            "Vehicle",
            "--field",
            "make",
            "--field",
            "photos",
            "--json-path",
            "/api/v1/others",
        ],
        &["`fields` names `photos`, which keeps files"],
    )
}

#[test]
fn a_unique_index_over_a_counter_is_refused() -> Result<(), String> {
    let app = support::scratch("row-counter", &golden())?;
    support::refused(
        &app,
        &[
            "make:entity",
            "Ticket",
            "--field",
            "code:string:40:counter(T-,4)",
            "--read",
            "user",
            "--write",
            "admin",
            "--unique",
            "code",
        ],
        &["a unique index is over `code`, a counter, which has one of its own"],
    )?;
    // A counter finds one row as a unique index does.
    support::done(
        &app,
        &[
            "make:entity",
            "Ticket",
            "--field",
            "code:string:40:counter(T-,4)",
            "--read",
            "user",
            "--write",
            "admin",
            "--delete",
            "admin",
        ],
    )?;
    support::done(&app, &["make:crud", "Ticket"])?;
    support::done(
        &app,
        &[
            "make:page",
            "TicketPage",
            "--path",
            "/tickets-by-code/{ticket:code}",
        ],
    )?;
    Ok(())
}

#[test]
fn a_row_page_that_shows_what_it_may_not_is_refused() -> Result<(), String> {
    let app = support::scratch("row-shows", &golden())?;
    let refusals: [(&[&str], &str); 8] = [
        (&["profit"], "who may see `profit` is"),
        (&["vehicle.cost"], "who may see `Vehicle`'s `cost` is"),
        (
            &["vehicle"],
            "a reference: name a field of the row it refers to",
        ),
        (&["nothing"], "`Sale` has no field `nothing`"),
        (&["vehicle.nothing"], "`Vehicle` has no field `nothing`"),
        (&["price.make"], "`price` refers to no row"),
        (&["price", "price"], "`shows` names `price` twice"),
        (&["sold_on", "vehicle.slug=Slug"], ""),
    ];
    for (shows, reason) in refusals {
        let mut arguments = vec!["make:page", "Other", "--path", "/sales/{sale}/other"];
        for show in shows {
            arguments.extend(["--show", show]);
        }
        if reason.is_empty() {
            support::done(&app, &[arguments.as_slice(), &["--dry-run"]].concat())?;
        } else {
            support::refused(&app, &arguments, &[reason])?;
        }
    }
    support::refused(
        &app,
        &[
            "make:page",
            "Other",
            "--path",
            "/sales/{sale}/other",
            "--access",
            "anyone",
            "--layout",
            "Print",
            "--show",
            "price",
        ],
        &["`shows` is for a page a user signs in for"],
    )
}

#[test]
fn a_row_page_called_by_what_it_does_not_show_or_a_second_guests_home_is_refused()
-> Result<(), String> {
    let app = support::scratch("row-called", &support::folder("recipes/role/golden"))?;
    support::done(&app, VEHICLE)?;
    let spec = "entities/vehicle.entity.toml";
    support::edit(&app, spec, "\n[[index]]", &format!("{PUBLIC}\n[[index]]"))?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["make:crud", "Vehicle"])?;
    let called = |path: &'static str, called: &'static str| {
        let mut arguments = other(path, "anyone");
        arguments.extend(["--called", called]);
        arguments
    };
    support::refused(
        &app,
        &called("/others", "{make}"),
        &["the page's path names no row"],
    )?;
    support::refused(
        &app,
        &called("/others/{vehicle}", "{slug} and {photos}"),
        &[
            "`called` names `{slug}`, which is not a field the page shows",
            "`called` names `{photos}`",
        ],
    )?;
    support::refused(
        &app,
        &called("/others/{vehicle}", "{make"),
        &["it names each field of the row in braces"],
    )?;
    let mut signed = other("/others", "user");
    signed.push("--for-guests");
    support::refused(&app, &signed, &["`for_guests` is a page for anyone's"])?;
    let mut row = other("/others/{vehicle}", "anyone");
    row.push("--for-guests");
    support::refused(
        &app,
        &row,
        &["`for_guests` is a page's whose path names no row"],
    )?;
    support::done(
        &app,
        &[
            "make:page",
            "Front",
            "--path",
            "/front",
            "--access",
            "anyone",
            "--for-guests",
        ],
    )?;
    let mut second = other("/others", "anyone");
    second.push("--for-guests");
    support::refused(
        &app,
        &second,
        &["one page is where a guest who opens `/` is sent"],
    )
}
