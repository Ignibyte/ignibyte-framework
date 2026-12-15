//! Two functions the surface names as handlers, in a file no recipe
//! wrote, and one it does not name.

pub async fn show() -> &'static str { // caught: elsewhere
    helper()
}

pub async fn store() -> &'static str { // caught: elsewhere
    helper()
}

fn helper() -> &'static str {
    "hand"
}
