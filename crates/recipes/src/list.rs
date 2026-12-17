//! The `[list]` table of an entity's spec: what its list shows, and how it is
//! searched, narrowed, ordered and added up.
// TICKET-067 draws the list, and refuses what it cannot.

use serde::Deserialize;

use crate::entity;

/// The rows on one page when the spec does not say.
const PER_PAGE: u32 = 20;

/// The order when the spec does not say: the newest first.
const NEWEST: &str = "created_at:desc";

/// The `[list]` table of a page's spec, or of an entity's for its crud.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct List {
    /// The entity whose rows a page lists; none in an entity's own.
    entity: Option<String>,
    /// The fields that are its columns, in order; the ones an entity's pages
    /// can show in a cell when left out.
    #[serde(default)]
    columns: Vec<String>,
    /// The fields a search reads; each that is text when left out.
    search: Option<Vec<String>>,
    /// The fields a visitor may narrow it by.
    #[serde(default)]
    filters: Vec<String>,
    /// The columns a visitor may order it by.
    #[serde(default)]
    sort: Vec<String>,
    /// What is said of every row that matches: `count`, or `sum:<field>`.
    #[serde(default)]
    totals: Vec<String>,
    /// The field it is ordered by, and `:desc` for the largest first.
    #[serde(default = "newest")]
    order: String,
    /// The rows on one page.
    #[serde(default = "rows")]
    per_page: u32,
}

/// The order of a list that names none.
fn newest() -> String {
    NEWEST.to_owned()
}

/// The rows on one page of a list that does not say.
const fn rows() -> u32 {
    PER_PAGE
}

/// The list of an entity that says nothing of its own.
impl Default for List {
    fn default() -> Self {
        Self {
            entity: None,
            columns: Vec::new(),
            search: None,
            filters: Vec::new(),
            sort: Vec::new(),
            totals: Vec::new(),
            order: newest(),
            per_page: rows(),
        }
    }
}

impl List {
    /// The text of the table, which a spec names `table`, as a command writes
    /// it.
    pub(crate) fn text(&self, table: &str) -> String {
        let mut out = format!("\n[{table}]\n");
        if let Some(entity) = &self.entity {
            out.push_str(&format!("entity = {}\n", entity::quote(entity)));
        }
        let array = |key: &str, all: &[String]| {
            if all.is_empty() {
                String::new()
            } else {
                entity::array(key, all)
            }
        };
        out.push_str(&array("columns", &self.columns));
        if let Some(search) = &self.search {
            out.push_str(&entity::array("search", search));
        }
        for (key, all) in [
            ("filters", &self.filters),
            ("sort", &self.sort),
            ("totals", &self.totals),
        ] {
            out.push_str(&array(key, all));
        }
        out.push_str(&format!(
            "order = {}\nper_page = {}\n",
            entity::quote(&self.order),
            self.per_page
        ));
        out
    }
}
