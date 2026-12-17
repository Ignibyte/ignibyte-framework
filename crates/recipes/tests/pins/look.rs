//! The app's look: what `look.toml` sets and refuses, and that the files of an
//! app's own look are never written over.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The stylesheet of the look.
const STYLESHEET: &str = "resources/css/ignibyte.css";

/// The component that draws the logo.
const LOGO: &str = "resources/views/components/ui/logo.html";

/// One component of it.
const BUTTON: &str = "resources/views/components/ui/button.html";

/// An app with the shell and the base look, in a fresh folder named `name`.
fn base(name: &str) -> Result<PathBuf, String> {
    support::scratch(name, &support::folder("recipes/shell/golden"))
}

/// An app with the shell and a look of its own, in a fresh folder.
fn own(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &support::seed())?;
    support::done(&app, &["make:shell", "--look", "own"])?;
    Ok(app)
}

/// Writes `text` as the `look.toml` of `app`.
fn look(app: &Path, text: &str) -> Result<(), String> {
    fs::write(app.join("look.toml"), text).map_err(|error| format!("look.toml: {error}"))
}

#[test]
fn what_look_toml_sets_is_in_the_stylesheet_and_nowhere_else() -> Result<(), String> {
    let app = base("look-set")?;
    let before = support::tree(&app)?;
    look(
        &app,
        "look = \"base\"\nradius = \"0px\"\nfont = \"'Open Sans', sans-serif\"\n\n\
         [colors]\nprimary = \"#0060ae\"\naccent = \"oklch(0.5 0.1 250 / 50%)\"\n",
    )?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &["stale resources/css/ignibyte.css"],
    )?;
    support::done(&app, &["regenerate"])?;
    let changed = support::differences(&before, &support::tree(&app)?);
    let names: Vec<&str> = changed
        .iter()
        .filter_map(|line| line.split(' ').nth(1))
        .collect();
    if names != ["look.toml", STYLESHEET] {
        return Err(format!("a color, a radius and a font change {changed:?}"));
    }
    let text = fs::read_to_string(app.join(STYLESHEET)).map_err(|error| error.to_string())?;
    for want in [
        "    --color-primary: #0060ae;\n",
        "    --color-accent: oklch(0.5 0.1 250 / 50%);\n",
        "        font-family: 'Open Sans', sans-serif;\n",
    ] {
        if text.matches(want).count() != 1 {
            return Err(format!(
                "the stylesheet does not hold `{want}` once:\n{text}"
            ));
        }
    }
    // Each corner of both modes.
    if text.matches("    --radius-").count() != 6 || text.matches(": 0px;\n").count() != 6 {
        return Err(format!("a corner is not `0px`:\n{text}"));
    }
    Ok(())
}

#[test]
fn the_first_mode_is_the_apps_to_say() -> Result<(), String> {
    const SCRIPT: &str = "resources/views/page/look.html";
    let app = base("look-theme")?;
    let read =
        |path: &str| fs::read_to_string(app.join(path)).map_err(|error| format!("{path}: {error}"));
    let plain = read(SCRIPT)?;
    look(&app, "look = \"base\"\ntheme = \"dark\"\n")?;
    support::done(&app, &["regenerate"])?;
    let dark = read(SCRIPT)?;
    if dark != plain.replace("const first = 'system';", "const first = 'dark';") || dark == plain {
        return Err(format!("the page is not dark at first:\n{dark}"));
    }
    // With no script the server's word stands.
    for path in ["page/document.html", "errors/419.html"] {
        let text = read(&format!("resources/views/{path}"))?;
        if !text.contains("<html lang=\"en\" data-theme=\"dark\">") {
            return Err(format!("{path} does not say that it is dark:\n{text}"));
        }
    }
    // Handing the look over changes nothing a visitor sees.
    support::done(&app, &["look", "own"])?;
    support::done(&app, &["regenerate", "--check"])?;
    if read(SCRIPT)? != dark || !read("look.toml")?.ends_with("\ntheme = \"dark\"\n") {
        return Err("an app's own look lost the mode it began in".to_owned());
    }
    Ok(())
}

#[test]
fn a_dark_color_is_the_dark_pages_alone() -> Result<(), String> {
    let app = base("look-dark")?;
    look(
        &app,
        "look = \"base\"\n[colors]\nprimary = \"#0060ae\"\n[dark]\nprimary = \"#66b0ee\"\n",
    )?;
    support::done(&app, &["regenerate"])?;
    let text = fs::read_to_string(app.join(STYLESHEET)).map_err(|error| error.to_string())?;
    let (light, dark) = text
        .split_once("\n    name: 'dark';\n")
        .ok_or_else(|| format!("the stylesheet has no dark theme:\n{text}"))?;
    for (block, want) in [(light, "#0060ae"), (dark, "#66b0ee")] {
        let line = format!("    --color-primary: {want};\n");
        if block.matches(&line).count() != 1 || text.matches(&line).count() != 1 {
            return Err(format!("`{want}` is not once in its own block:\n{text}"));
        }
    }
    Ok(())
}

#[test]
fn a_logo_is_drawn_and_stands_for_the_dark_one_it_lacks() -> Result<(), String> {
    let app = base("look-logo")?;
    let public = app.join("public");
    fs::create_dir_all(&public).map_err(|error| format!("public: {error}"))?;
    for name in ["logo.svg", "logo-dark.svg"] {
        fs::write(
            public.join(name),
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>\n",
        )
        .map_err(|error| format!("{name}: {error}"))?;
    }
    for (given, drawn) in [
        (
            "light = \"/logo.svg\"",
            "\n<img src=\"/logo.svg\" alt=\"{{ app_name }}\" class=\"h-8 w-auto\">\n",
        ),
        (
            "light = \"/logo.svg\"\ndark = \"/logo-dark.svg\"",
            "\n<img src=\"/logo.svg\" alt=\"{{ app_name }}\" class=\"dark:hidden h-8 w-auto\">\n\
             <img src=\"/logo-dark.svg\" alt=\"{{ app_name }}\" class=\"hidden dark:block h-8 w-auto\">\n",
        ),
    ] {
        look(&app, &format!("look = \"base\"\n[logo]\n{given}\n"))?;
        support::done(&app, &["regenerate"])?;
        let text = fs::read_to_string(app.join(LOGO)).map_err(|error| error.to_string())?;
        if !text.contains(drawn) {
            return Err(format!("the logo does not hold `{drawn}`:\n{text}"));
        }
    }
    Ok(())
}

#[test]
fn look_toml_is_refused_by_its_key() -> Result<(), String> {
    let app = base("look-refused")?;
    // Each line of a `look.toml`, and what the refusal says.
    let planted = [
        ("look = \"mine\"", "look.toml: unknown variant `mine`"),
        ("look = \"base\"\nshade = \"red\"", "unknown field `shade`"),
        (
            "look = \"base\"\ntheme = \"dim\"",
            "unknown variant `dim`, expected one of `system`, `dark`, `light`",
        ),
        ("look = \"base\"\nradius = \"2\"", "`radius` is `2`"),
        ("look = \"base\"\nradius = \"0\"", "`radius` is `0`"),
        ("look = \"base\"\nradius = \"calc(1px)\"", "`radius` is"),
        ("look = \"base\"\nfont = \"url(x)\"", "`font` is `url(x)`"),
        (
            "look = \"base\"\nfont = \"Open Sans\"",
            "`font` is `Open Sans`",
        ),
        ("look = \"base\"\nfont = \"a; } body { x\"", "`font` is"),
        (
            "look = \"base\"\n[colors]\nprimry = \"#000\"",
            "`colors.primry` is no color of the look; they are base-100,",
        ),
        (
            "look = \"base\"\n[colors]\nradius = \"#000\"",
            "`colors.radius` is no color",
        ),
        (
            "look = \"base\"\n[colors]\nprimary = \"red; } body {\"",
            "`colors.primary` is `red; } body {`",
        ),
        (
            "look = \"base\"\n[colors]\nprimary = \"rgb(1 2)\"",
            "`colors.primary` is `rgb(1 2)`",
        ),
        (
            "look = \"base\"\n[colors]\nprimary = \"#12345\"",
            "`colors.primary` is `#12345`",
        ),
        (
            "look = \"own\"\n[colors]\nprimary = \"#000\"",
            "`look = \"own\"` sets no `radius`, `font`, `colors`, `dark` or `logo`",
        ),
        (
            "look = \"base\"\n[dark]\nprimry = \"#000\"",
            "`dark.primry` is no color of the look; they are base-100,",
        ),
        (
            "look = \"base\"\n[dark]\nprimary = \"red\"",
            "`dark.primary` is `red`",
        ),
        (
            "look = \"base\"\n[logo]\nlight = \"/gone.svg\"",
            "`logo.light` is `/gone.svg`, and there is no `public/gone.svg`",
        ),
        (
            "look = \"base\"\n[logo]\nlight = \"https://example.com/logo.svg\"",
            "a logo is a file of `public/` by its address",
        ),
        (
            "look = \"base\"\n[logo]\nlight = \"/../logo.svg\"",
            "`logo.light` is `/../logo.svg`, and a logo is",
        ),
        (
            "look = \"base\"\n[logo]\ndark = \"/gone.svg\"",
            "`logo.dark` is set and `logo.light` is not",
        ),
    ];
    for (text, says) in planted {
        look(&app, &format!("{text}\n"))?;
        support::refused(&app, &["regenerate"], &[says])?;
    }
    let app = support::scratch("look-no-look", &support::seed())?;
    support::refused(
        &app,
        &["make:shell", "--look", "mine"],
        &["`--look mine` is no look"],
    )
}

#[test]
fn an_own_look_is_the_bases_files_without_their_header() -> Result<(), String> {
    let app = own("look-own")?;
    let theirs = support::tree(&support::folder("recipes/shell/golden"))?;
    let mut handed = 0;
    for (path, bytes) in support::tree(&app)? {
        let wanted = theirs
            .get(&path)
            .ok_or_else(|| format!("{path} is not in a base app"))?;
        if bytes == *wanted || path == "look.toml" {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let wanted = String::from_utf8_lossy(wanted).into_owned();
        let without = wanted
            .split_once('\n')
            .map(|(_, rest)| rest.strip_prefix('\n').unwrap_or(rest));
        if text.contains("@generated") || without != Some(text.as_str()) {
            return Err(format!("{path} is not the base's, less its header"));
        }
        handed += 1;
    }
    // The components, the layout and the stylesheet.
    if handed < 20 {
        return Err(format!("only {handed} files of the look are the app's"));
    }
    support::edit(&app, BUTTON, "btn-primary", "btn-neutral")?;
    support::edit(&app, STYLESHEET, "--depth: 0;", "--depth: 1;")?;
    let before = support::tree(&app)?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    let written = support::differences(&before, &support::tree(&app)?);
    if !written.is_empty() {
        return Err(written.join("\n"));
    }
    // The recipes' pages stand on a component that is gone.
    fs::remove_file(app.join(BUTTON)).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate", "--check"],
        &["missing resources/views/components/ui/button.html"],
    )
}

#[test]
fn look_own_hands_the_files_over_as_they_are() -> Result<(), String> {
    let app = base("look-hand-over")?;
    look(&app, "look = \"base\"\n[colors]\nprimary = \"#0060ae\"\n")?;
    support::refused(
        &app,
        &["look", "own"],
        &[
            "run `ignibyte regenerate` first",
            "stale resources/css/ignibyte.css",
        ],
    )?;
    support::done(&app, &["regenerate"])?;
    let before = support::tree(&app)?;
    support::done(&app, &["look", "own", "--dry-run"])?;
    let written = support::differences(&before, &support::tree(&app)?);
    if !written.is_empty() {
        return Err(format!("the dry run wrote {written:?}"));
    }
    support::done(&app, &["look", "own"])?;
    let text = fs::read_to_string(app.join(STYLESHEET)).map_err(|error| error.to_string())?;
    if !text.contains("--color-primary: #0060ae;") || text.contains("@generated") {
        return Err(format!(
            "the stylesheet is not the app's as it was:\n{text}"
        ));
    }
    support::done(&app, &["regenerate", "--check"])?;
    support::refused(
        &app,
        &["look", "own"],
        &["says the look is the app's already"],
    )?;
    // Nothing but the look changed hands.
    let fresh = support::tree(&own("look-fresh")?)?;
    let found = support::tree(&app)?;
    let other = support::differences(&fresh, &found);
    if other.len() == 1 && other.iter().all(|line| line.contains(STYLESHEET)) {
        Ok(())
    } else {
        Err(format!(
            "it differs from an app made with its own look in {other:?}"
        ))
    }
}

#[test]
fn a_look_of_the_apps_is_never_written_over() -> Result<(), String> {
    let app = own("look-kept")?;
    support::edit(&app, BUTTON, "btn-primary", "btn-neutral")?;
    look(&app, "look = \"base\"\n")?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "ignibyte.css` and ",
            "more of the look's files",
            "the base look would write over it",
        ],
    )?;
    fs::remove_file(app.join("look.toml")).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "ignibyte.css` and ",
            "with no `look.toml` the base look would write over it",
        ],
    )?;
    let app = base("look-claimed")?;
    look(&app, "look = \"own\"\n")?;
    support::refused(
        &app,
        &["regenerate"],
        &[
            "ignibyte.css` and ",
            "still Ignibyte's",
            "then run `ignibyte look own`",
        ],
    )
}

#[test]
fn an_app_from_before_looks_is_given_the_base() -> Result<(), String> {
    let app = base("look-older")?;
    let before = support::tree(&app)?;
    fs::remove_file(app.join("look.toml")).map_err(|error| error.to_string())?;
    support::refused(&app, &["regenerate", "--check"], &["missing look.toml"])?;
    support::done(&app, &["regenerate"])?;
    let written = support::differences(&before, &support::tree(&app)?);
    if written.is_empty() {
        Ok(())
    } else {
        Err(written.join("\n"))
    }
}
