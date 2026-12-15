//! A model in a file no recipe wrote. A doc comment that names `#[model]`
//! marks nothing, and neither does a string: "#[model]".

/// Like `#[model]`, by hand.
#[model(table = "orders")] // caught: elsewhere
pub struct Order {
    pub id: u64,
    pub note: &'static str,
}

/// Plain data is nobody's capability.
#[derive(Clone, Debug, Serialize)]
pub struct Total {
    pub cents: i64,
}
