//! The words of a qualification's project: one page under a name that was drawn for this run, told
//! by a capability whose one scenario opens it in a browser.

/// The file of the scenario, which the recipe leaves to be written.
pub(crate) const SCENARIO: &str = "tests/product/open-probe/open-probe.spec.ts";

/// The name of the change that is worked as a run.
pub(crate) const CHANGE: &str = "try-the-probe";

/// The first letter of `word` as a capital.
fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The path of the page named by `word`.
pub(crate) fn path(word: &str) -> String {
    format!("/probe-{word}")
}

/// `words` as a recipe is given them.
fn own(words: &[&str]) -> Vec<String> {
    words.iter().map(|one| (*one).to_owned()).collect()
}

/// The recipes before the build, in order, for the page named by `word`.
pub(crate) fn recipes(word: &str) -> [Vec<String>; 3] {
    let path = path(word);
    let page = format!("Probe{}", capital(word));
    let label = format!("Probe {word}");
    let uses = format!("page:probe-{word}");
    [
        own(&[
            "make:page",
            &page,
            "--path",
            &path,
            "--label",
            &label,
            "--access",
            "anyone",
        ]),
        own(&[
            "make:product",
            "--promise",
            "Shows that this flavor works on this machine.",
            "--audience",
            "Whoever qualifies it.",
        ]),
        own(&[
            "make:capability",
            "open-probe",
            "--about",
            "Open the page of this run.",
            "--actor",
            "anyone",
            "--use",
            &uses,
            "--starts",
            &path,
            "--step",
            "look at it",
            "--outcome",
            "it is called as this run named it",
        ]),
    ]
}

/// The scenario, written, for the page named by `word`.
pub(crate) fn scenario(word: &str) -> String {
    format!(
        "// The scenario `open-probe` of `product/capabilities/open-probe.toml`.

import {{ expect }} from '@playwright/test';

import {{ scenario }} from '../scenario';

scenario('open-probe/open-probe', {{
    starts: [
        '/probe-{word}',
        async ({{ page }}) => {{
            await page.goto('/probe-{word}');
        }},
    ],
    steps: [
        [
            'look at it',
            async ({{ page }}) => {{
                await expect(page).toHaveURL(/probe-{word}$/);
            }},
        ],
    ],
    outcome: [
        'it is called as this run named it',
        async ({{ page }}) => {{
            await expect(page.getByRole('heading', {{ name: 'Probe {word}' }})).toBeVisible();
        }},
    ],
}});
"
    )
}

/// The recipe of the change that is worked as a run.
pub(crate) fn change() -> Vec<String> {
    own(&[
        "make:spec",
        CHANGE,
        "--intent",
        "Say on the page which run it is of.",
        "--capability",
        "open-probe",
    ])
}
