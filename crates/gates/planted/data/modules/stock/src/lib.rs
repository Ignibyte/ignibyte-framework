//! A module that names `query`, `raw` and `table` of its own.

/// None of these is a table by its text.
pub fn fine(table: &str) -> String {
    let raw = query(table);
    raw
}

/// The module's.
fn query(table: &str) -> String {
    table.to_owned()
}
