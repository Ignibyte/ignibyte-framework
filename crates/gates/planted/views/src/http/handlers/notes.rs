//! The handlers' pages. Each line the views detector must name is marked.

/// Every name its template reads is given, one by another name.
#[derive(Serialize)]
pub struct NotePage {
    note: Note,
    #[serde(skip_serializing_if = "Option::is_none", rename = "canEdit")]
    can_edit: bool,
}

impl Page for NotePage {
    const VIEW: &'static str = "notes.show";
}

/// Its template reads `total`, and it is gone from here.
#[derive(Serialize)]
pub struct ListPage {
    rows: Vec<Note>,
}

impl Page for ListPage {
    const VIEW: &'static str = "notes.index";
}

pub struct GonePage {}

impl Page for GonePage {
    const VIEW: &'static str = "notes.gone"; // caught: absent
}

/// The layout's `path` would be this one.
pub struct TakenPage {
    path: String,
}

impl Page for TakenPage {
    const VIEW: &'static str = "parts.foot"; // caught: taken
}

/// A template that does not compile is named once, where it is.
pub struct BrokenPage {}

impl Page for BrokenPage {
    const VIEW: &'static str = "notes.broken";
}

/// A view drawn beside the pages, and what only looks like one.
pub fn show() {
    view("notes.show", data! { note => 1 }); // caught: loose
    laravel::view::view("notes.show", ()); // caught: loose
    response.view(1);
}

fn view(name: &str) {}
