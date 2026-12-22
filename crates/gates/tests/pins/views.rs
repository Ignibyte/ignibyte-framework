//! The views detector's planted cases (CONSTITUTION §0). `planted/views/` is an
//! app whose violating lines are marked `caught: <rule>`. The detector must name
//! exactly those lines with those rules, and nothing in an app only recipes
//! wrote.

use std::collections::BTreeSet;
use std::path::Path;

use ignibyte_gates::views;

use crate::support;
use crate::support::Case;

/// The planted app.
const PLANTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/planted/views");

/// How many lines of it are marked.
const MARKS: usize = 32;

/// The apps with pages, which only recipes wrote: the shell's alone, a page and a
/// layout of the app's own, blocks, and pages made from drafts.
const PAGES: [&str; 4] = [
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/shell/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/page/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/block/golden"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../recipes/recipes/vibe/golden"
    ),
];

#[test]
fn the_planted_views_cases_are_each_named() -> Result<(), String> {
    let root = Path::new(PLANTED);
    let marked = support::marks(root)?;
    let found: BTreeSet<Case> = views::check(root)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|finding| (finding.path, finding.line, finding.rule.name().to_owned()))
        .collect();
    if marked.len() == MARKS && marked == found {
        return Ok(());
    }
    Err(format!(
        "the views detector and the {MARKS} marks in {PLANTED} disagree: marked {marked:#?}; \
         named {found:#?}"
    ))
}

/// The form view of the planted app.
const FORM: &str = "resources/views/components/ui/form-view.html";

/// A component, or a part, a form view may draw what changed with.
const TOLD: &str = "resources/views/components/app/told.html";

/// Another, which the first may draw with.
const TELLER: &str = "resources/views/components/app/teller.html";

/// What says which fields changed.
const READS: &str = "{{ form.fields|selectattr(\"is_changed\")|map(attribute=\"label\")|join }}";

/// What reads a property whose name only begins as the change's does.
const LIKE: &str = "{% if field.is_changed_extra or form.fields|selectattr(\"is_changed_extra\") %}Changed.{% endif %}";

/// A form view that is judged, and whether it is named.
struct Judged {
    /// What it is.
    says: &'static str,
    /// What is put above its macro.
    above: &'static str,
    /// What is put into its form.
    inside: &'static str,
    /// The file [`TOLD`], with `READS` and `LIKE` for those two.
    told: &'static str,
    /// The file [`TELLER`], in the same way.
    teller: &'static str,
    /// Whether the form view is `unsaid`.
    is_named: bool,
}

/// A form view that draws nothing more, beside no other file.
const BARE: Judged = Judged {
    says: "",
    above: "",
    inside: "",
    told: "",
    teller: "",
    is_named: true,
};

/// Imports the macro of [`TOLD`].
const FROM: &str = "{% from \"components.app.told\" import told %}";

/// A macro of [`TOLD`] that reads what changed.
const TELLS: &str = "{% macro told(form) %}READS{% endmacro %}";

/// The form views judged: what is drawn counts, and what is only there does not.
const CASES: [Judged; 22] = [
    Judged {
        says: "reads it itself",
        inside: "READS",
        is_named: false,
        ..BARE
    },
    Judged {
        says: "reads it of a field",
        inside: "{% if field.is_changed %}Changed.{% endif %}",
        is_named: false,
        ..BARE
    },
    Judged {
        says: "reads a longer name",
        inside: "LIKE",
        ..BARE
    },
    Judged {
        says: "names it in a comment",
        inside: "{# READS #}",
        ..BARE
    },
    Judged {
        says: "gives a prop of its name",
        above: FROM,
        inside: "{{ told(form, is_changed=false) }}",
        told: "{% macro told(form, is_changed) %}Changed.{% endmacro %}",
        ..BARE
    },
    Judged {
        says: "reads it above its macro",
        above: "{% set changed = form.fields|selectattr(\"is_changed\") %}",
        ..BARE
    },
    Judged {
        says: "imports a component and never calls it",
        above: FROM,
        told: TELLS,
        ..BARE
    },
    Judged {
        says: "calls it in a comment",
        above: FROM,
        inside: "{# {{ told(form) }} #}",
        told: TELLS,
        ..BARE
    },
    Judged {
        says: "calls it",
        above: FROM,
        inside: "{{ told(form) }}",
        told: TELLS,
        is_named: false,
        ..BARE
    },
    Judged {
        says: "calls it by a call block",
        above: FROM,
        inside: "{% call told(form) %}.{% endcall %}",
        told: TELLS,
        is_named: false,
        ..BARE
    },
    Judged {
        says: "calls it by another name",
        above: "{% from \"components.app.told\" import told as tell %}",
        inside: "{{ tell(form) }}",
        told: TELLS,
        is_named: false,
        ..BARE
    },
    Judged {
        says: "calls it of the whole template",
        above: "{% import \"components.app.told\" as app %}",
        inside: "{{ app.told(form) }}",
        told: TELLS,
        is_named: false,
        ..BARE
    },
    Judged {
        says: "calls one that reads a longer name",
        above: FROM,
        inside: "{{ told(form) }}",
        told: "{% macro told(form) %}LIKE{% endmacro %}",
        ..BARE
    },
    Judged {
        says: "calls one that names it in a comment",
        above: FROM,
        inside: "{{ told(form) }}",
        told: "{% macro told(form) %}{# READS #}{% endmacro %}",
        ..BARE
    },
    Judged {
        says: "calls one beside a macro that reads it",
        above: FROM,
        inside: "{{ told(form) }}",
        told: "{% macro told(form) %}Changed.{% endmacro %}{% macro unused(form) %}READS{% endmacro %}",
        ..BARE
    },
    Judged {
        says: "calls one that calls one that reads it",
        above: FROM,
        inside: "{{ told(form) }}",
        told: "{% from \"components.app.teller\" import teller %}{% macro told(form) %}{{ teller(form) }}{% endmacro %}",
        teller: "{% macro teller(form) %}READS{% endmacro %}",
        is_named: false,
    },
    Judged {
        says: "calls one that only imports one that reads it",
        above: FROM,
        inside: "{{ told(form) }}",
        told: "{% from \"components.app.teller\" import teller %}{% macro told(form) %}Changed.{% endmacro %}",
        teller: "{% macro teller(form) %}READS{% endmacro %}",
        ..BARE
    },
    Judged {
        says: "calls two that call each other",
        above: FROM,
        inside: "{{ told(form) }}",
        told: "{% from \"components.app.teller\" import teller %}{% macro told(form) %}{{ teller(form) }}{% endmacro %}",
        teller: "{% from \"components.app.told\" import told %}{% macro teller(form) %}{{ told(form) }}{% endmacro %}",
        ..BARE
    },
    Judged {
        says: "includes a part that reads it",
        inside: "{% include \"components.app.told\" %}",
        told: "READS",
        is_named: false,
        ..BARE
    },
    Judged {
        says: "includes a part above its macro",
        above: "{% include \"components.app.told\" %}",
        told: "READS",
        ..BARE
    },
    Judged {
        says: "has a macro it never calls",
        above: TELLS,
        ..BARE
    },
    Judged {
        says: "calls a macro of its own",
        above: TELLS,
        inside: "{{ told(form) }}",
        is_named: false,
        ..BARE
    },
];

/// What changed is said by what the form view draws: itself, a component it calls or
/// a part it includes, and what those draw. The app's files are only read.
#[test]
fn a_form_view_says_what_changed_by_what_it_draws() -> Result<(), String> {
    let mut faults = Vec::new();
    for case in &CASES {
        let app = support::copy(Path::new(PLANTED), "views-unsaid")?;
        let whole = |text: &str| text.replace("READS", READS).replace("LIKE", LIKE);
        let view = std::fs::read_to_string(app.join(FORM)).map_err(|error| error.to_string())?;
        let view = view
            .replace("{% macro", &format!("{}{{% macro", whole(case.above)))
            .replace("</form>", &format!("{}</form>", whole(case.inside)));
        let files = [
            (FORM, view),
            (TOLD, whole(case.told)),
            (TELLER, whole(case.teller)),
        ];
        for (path, text) in &files {
            let path = app.join(path);
            let folder = path.parent().ok_or("a file with no folder")?;
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            std::fs::write(&path, text).map_err(|error| error.to_string())?;
        }
        let found = views::check(&app).map_err(|error| error.to_string())?;
        if found.iter().any(|one| one.rule.name() == "unsaid") != case.is_named {
            let not = if case.is_named { "not " } else { "" };
            faults.push(format!("a form view that {} is {not}named", case.says));
        }
        for (path, text) in &files {
            if std::fs::read_to_string(app.join(path)).ok().as_ref() != Some(text) {
                faults.push(format!(
                    "a form view that {}: {path} was changed",
                    case.says
                ));
            }
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n"))
    }
}

#[test]
fn the_pages_recipes_wrote_read_what_they_are_given() -> Result<(), String> {
    let mut found = Vec::new();
    for app in PAGES {
        found.extend(views::check(Path::new(app)).map_err(|error| error.to_string())?);
    }
    if found.is_empty() {
        return Ok(());
    }
    let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
    Err(lines.join("\n"))
}
