//! The rows that refer to a row, listed on its crud's page: the golden, a notice
//! that lists the incidents naming it, which some roles alone may read, and what
//! is refused of a `[[referred]]`.

use std::path::Path;
use std::path::PathBuf;

use crate::support;

/// The golden: the role recipe's, with a notice listing its incidents.
fn golden() -> PathBuf {
    support::folder("recipes/crud/referred")
}

/// The notice's spec.
const NOTICE: &str = "entities/notice.entity.toml";

/// The last line of the notice's spec, after which a case adds its own.
const LAST: &str = "urgent = { type = \"bool\", default = false }\n";

/// Gives the notice of `app` the `[[referred]]` `table`.
fn refer(app: &Path, table: &str) -> Result<(), String> {
    support::edit(app, NOTICE, LAST, &format!("{LAST}\n[[referred]]\n{table}"))
}

#[test]
fn a_rows_page_lists_the_rows_that_refer_to_it_as_its_golden_says() -> Result<(), String> {
    let app = support::scratch("referred-golden", &support::folder("recipes/role/golden"))?;
    refer(
        &app,
        "from = \"Incident\"\nby = \"notice\"\ncolumns = [\"title\"]\nmost = 5\n",
    )?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

#[test]
fn a_referred_list_that_cannot_be_is_refused() -> Result<(), String> {
    let cases: [(&str, &str); 6] = [
        (
            "from = \"Nothing\"\nby = \"notice\"\ncolumns = [\"title\"]\n",
            "names no entity of the app's",
        ),
        (
            "from = \"Incident\"\nby = \"title\"\ncolumns = [\"title\"]\n",
            "is `by` `title`, which is no reference of it to `Notice`",
        ),
        (
            "from = \"Incident\"\nby = \"notice\"\ncolumns = []\n",
            "shows no `columns`",
        ),
        (
            "from = \"Incident\"\nby = \"notice\"\ncolumns = [\"cost\"]\n",
            "shows the field `cost`, for some roles alone",
        ),
        (
            "from = \"Incident\"\nby = \"notice\"\ncolumns = [\"notice\"]\n",
            "shows the field `notice`, a reference",
        ),
        (
            "from = \"Incident\"\nby = \"notice\"\ncolumns = [\"title\"]\nmost = 0\n",
            "shows `most` rows, 1 to 100",
        ),
    ];
    for (index, (table, reason)) in cases.into_iter().enumerate() {
        let app = support::scratch(
            &format!("referred-refused-{index}"),
            &support::folder("recipes/role/golden"),
        )?;
        refer(&app, table)?;
        support::refused(&app, &["regenerate"], &[reason])?;
    }
    Ok(())
}
