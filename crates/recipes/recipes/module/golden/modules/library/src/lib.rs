//! The `Library` module: a Laravel package of the app's. It touches only
//! its own tables, and knows a user only by id. This file is the module's,
//! but for the lines between the markers.

// @generated:begin ignibyte module
pub mod models;
pub mod provider;

pub use provider::Provider;
// @generated:end
