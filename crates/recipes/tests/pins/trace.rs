//! `ignibyte trace`: an app whose model and surface agree passes, and each
//! difference planted, in the model or in the surface, is named.

use std::fs;
use std::path::PathBuf;

use crate::product;
use crate::support;

/// The surface that the product golden's model tells.
const SURFACE: &str = "surface.jsonl";

/// The folder of the capabilities.
const CAPABILITIES: &str = "product/capabilities";

/// A fresh app whose model and surface agree.
fn told(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &product::golden())?;
    support::copy(&support::folder("tests/pins/fixtures/trace"), &app)?;
    Ok(app)
}

#[test]
fn a_told_app_passes_the_trace() -> Result<(), String> {
    let app = told("trace-told")?;
    let printed = support::done(&app, &["trace"])?.stdout;
    let want = "ignibyte trace: the model and the surface agree (capabilities 2, rules 1, things of \
                the app's own 9)";
    if printed.trim() == want {
        Ok(())
    } else {
        Err(format!("the trace must print `{want}`: {printed}"))
    }
}

#[test]
fn an_app_with_no_model_or_no_surface_is_refused() -> Result<(), String> {
    let app = support::scratch("trace-missing", &support::seed())?;
    support::refused(
        &app,
        &["trace"],
        &["`product/product.toml` is missing", "ignibyte make:product"],
    )?;
    let app = support::scratch("trace-no-surface", &product::golden())?;
    support::refused(&app, &["trace"], &["`surface.jsonl` is missing"])
}

#[test]
fn a_deleted_capability_is_named_by_what_it_used() -> Result<(), String> {
    let cases: [(&str, &[&str]); 2] = [
        (
            "finish-task",
            &[
                "untold entity:Task:",
                "untold page:tasks/index:",
                "untold route:GET /tasks:",
                "untold route:DELETE /tasks/{id}:",
                "unheld product/rules/own-tasks.toml:",
                "unkept product/rules/own-tasks.toml:",
            ],
        ),
        (
            "send-digest",
            &["untold command:digests:send:", "untold job:SendDigest:"],
        ),
    ];
    for (name, wanted) in cases {
        let app = told(&format!("trace-deleted-{name}"))?;
        let path = format!("{CAPABILITIES}/{name}.toml");
        fs::remove_file(app.join(&path)).map_err(|error| format!("{path}: {error}"))?;
        support::refused(&app, &["trace"], wanted)?;
    }
    Ok(())
}

#[test]
fn a_role_and_the_capabilities_it_does_are_held_to_each_other() -> Result<(), String> {
    let app = told("trace-role")?;
    let folder = app.join("roles");
    fs::create_dir_all(&folder).map_err(|error| format!("roles: {error}"))?;
    fs::write(
        folder.join("admin.role.toml"),
        "name = \"admin\"\nabout = \"Runs the place.\"\n",
    )
    .map_err(|error| format!("roles/admin.role.toml: {error}"))?;
    support::refused(&app, &["trace"], &["untold role:admin:"])?;
    let model = app.join("product/product.toml");
    let before = fs::read_to_string(&model).map_err(|error| format!("product: {error}"))?;
    let left = "\n[[untold]]\nuse = \"role:admin\"\nreason = \"nobody has it yet\"\n";
    fs::write(&model, format!("{before}{left}")).map_err(|error| format!("product: {error}"))?;
    support::done(&app, &["trace"])?;
    let capability = format!("{CAPABILITIES}/finish-task.toml");
    support::edit(&app, &capability, "actor = \"user\"", "actor = \"admin\"")?;
    support::refused(&app, &["trace"], &["told role:admin:"])?;
    fs::write(&model, before).map_err(|error| format!("product: {error}"))?;
    support::done(&app, &["trace"])?;
    support::edit(&app, &capability, "actor = \"admin\"", "actor = \"boss\"")?;
    support::refused(
        &app,
        &["trace"],
        &["unbuilt role:boss:", "untold role:admin:"],
    )
}

#[test]
fn an_outcome_may_expect_in_a_function_it_calls() -> Result<(), String> {
    const SPEC: &str = "tests/product/finish-task/from-the-list.spec.ts";
    const EXPECTS: &str = "expect(page.getByText('Call home')).toHaveCount(0)";
    const SHARED: &str = "tests/product/shared.ts";
    let app = told("trace-shared")?;
    support::edit(&app, SPEC, EXPECTS, "gone(page, { name: 'Call home' })")?;
    let shared = fs::read_to_string(app.join(SHARED)).map_err(|error| error.to_string())?;
    let with = |added: &str| {
        fs::write(app.join(SHARED), format!("{shared}\n{added}\n"))
            .map_err(|error| error.to_string())
    };
    // One that expects, by another it calls, which has a brace in a string.
    with(
        "export async function gone(page: Page, { name }: { name: string }): Promise<void> {\n    \
         await none(page, name);\n}\n\nasync function none(page: Page, name: string) {\n    const \
         odd = '}';\n    await expect(page.getByText(name + odd)).toHaveCount(0);\n}",
    )?;
    support::done(&app, &["trace"])?;
    with(
        "export const gone = async (page: Page, { name }: { name: string }): Promise<void> => \
         expect(page.getByText(name)).toHaveCount(0);",
    )?;
    support::done(&app, &["trace"])?;
    // One that does not, beside one that does.
    with(
        "export async function gone(page: Page, { name }: { name: string }): Promise<void> {\n    \
         await page.getByText(name).click();\n}\n\nexport async function here(page: Page) {\n    \
         await expect(page).toHaveURL('/');\n}",
    )?;
    support::refused(&app, &["trace"], &["its outcome expects nothing"])
}

#[test]
fn a_regular_expression_is_read_as_one() -> Result<(), String> {
    const SPEC: &str = "tests/product/finish-task/from-the-list.spec.ts";
    const STEP: &str = "async ({ page }) => page.getByText('Delete').click()";
    // A quote, a brace and an escaped slash in an expression, and a division.
    const READ: &str = "async ({ page }) => {\n                \
         const link = /https?:\\/\\/[^\\s\"<>\\\\]+\\/x/g;\n                \
         const odd = [/['{]/, 4 / 2 / 1];\n                \
         void [link, odd];\n                \
         await page.getByText('Delete').click();\n            }";
    let app = told("trace-regex")?;
    support::edit(&app, SPEC, STEP, READ)?;
    support::done(&app, &["trace"])?;
    support::edit(
        &app,
        SPEC,
        "expect(page.getByText('Call home')).toHaveCount(0)",
        "page.reload()",
    )?;
    support::refused(
        &app,
        &["trace"],
        &[&format!("unproved {SPEC}: its outcome expects nothing")],
    )
}

#[test]
fn a_spec_that_proves_nothing_is_named() -> Result<(), String> {
    let spec = "tests/product/finish-task/from-the-list.spec.ts";
    // The text replaced, what replaces it, and the reason.
    let cases = [
        (
            "async ({ page }) => page.getByText('Delete').click()",
            "unwritten",
            "a step is not written",
        ),
        (
            "async ({ page }) => page.getByText('Delete').click()",
            "async () => {\n            // Later.\n        }",
            "a step does nothing",
        ),
        (
            "expect(page.getByText('Call home')).toHaveCount(0)",
            "page.reload()",
            "its outcome expects nothing",
        ),
        (
            "scenario('finish-task/from-the-list'",
            "scenario('finish-task/another'",
            "it does not call `scenario('finish-task/from-the-list', …)`",
        ),
    ];
    for (from, to, reason) in cases {
        let app = told("trace-unproved")?;
        support::edit(&app, spec, from, to)?;
        support::refused(&app, &["trace"], &[&format!("unproved {spec}: {reason}")])?;
    }
    let app = told("trace-no-spec")?;
    fs::remove_file(app.join(spec)).map_err(|error| format!("{spec}: {error}"))?;
    support::refused(
        &app,
        &["trace"],
        &[&format!("unproved {spec}: it is missing")],
    )
}

#[test]
fn each_planted_difference_is_named() -> Result<(), String> {
    let finish = "product/capabilities/finish-task.toml";
    // The file, the text replaced, what replaces it, and the finding.
    let cases = [
        (
            SURFACE,
            "{\"kind\":\"command\",\"name\":\"serve\"",
            "{\"kind\":\"route\",\"methods\":[\"POST\"],\"uri\":\"/tasks/purge\",\"handler\":\
             \"app::http::handlers::tasks::purge\",\"middleware\":[]}\n{\"kind\":\"command\",\
             \"name\":\"serve\"",
            "untold route:POST /tasks/purge: no capability uses it",
        ),
        (
            SURFACE,
            "\"kind\":\"service\"",
            "\"kind\":\"page\"",
            "untold page:Digest:",
        ),
        (
            SURFACE,
            "\"name\":\"SendDigest\"",
            "\"name\":\"SendMail\"",
            "unbuilt job:SendDigest: product/capabilities/send-digest.toml uses it",
        ),
        (
            SURFACE,
            "/api/version",
            "/api/about",
            "unbuilt route:GET /api/version: product/product.toml leaves it untold",
        ),
        (
            finish,
            "\"entity:Task\",",
            "\"entity:Task\", \"page:error\",",
            "told page:error: a capability uses it",
        ),
        (
            finish,
            "[\"own-tasks\"]",
            "[\"own-tasks\", \"one-list\"]",
            "unwritten rule `one-list`: product/capabilities/finish-task.toml keeps it",
        ),
        (
            finish,
            "[\"own-tasks\"]",
            "[]",
            "unkept product/rules/own-tasks.toml: no capability has `own-tasks`",
        ),
        (
            "product/rules/own-tasks.toml",
            "/from-the-list",
            "/from-a-link",
            "`scenario:finish-task/from-a-link` is not a scenario of the model",
        ),
    ];
    for (path, from, to, wanted) in cases {
        let app = told("trace-planted")?;
        support::edit(&app, path, from, to)?;
        support::refused(&app, &["trace"], &[wanted])?;
    }
    Ok(())
}

#[test]
fn a_capability_may_name_a_role_not_made_yet() -> Result<(), String> {
    let app = told("trace-role-planned")?;
    let run = support::done(
        &app,
        &[
            "make:capability",
            "clear-tasks",
            "--about",
            "Take every task off the list.",
            "--actor",
            "shift-lead",
            "--use",
            "entity:Task",
            "--starts",
            "a user has two tasks",
            "--step",
            "clear the list",
            "--outcome",
            "it is empty",
        ],
    )?;
    let said = "`ignibyte make:role shift-lead --about …` makes it";
    if !run.stdout.contains(said) {
        return Err(format!(
            "it does not say how to get the role:\n{}",
            run.stdout
        ));
    }
    support::refused(
        &app,
        &["trace"],
        &["unbuilt role:shift-lead: product/capabilities/clear-tasks.toml says it does it"],
    )
}
