//! What every page is given.

pub struct Shared {
    user: Option<String>,
    path: String,
    frame: &'static str,
    only: Vec<&'static str>,
}

/// The page's own module may draw a view.
pub fn draw() {
    view("page.document", ());
}
