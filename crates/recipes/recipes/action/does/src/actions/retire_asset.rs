//! The action `RetireAsset`: An asset is taken out of use for good. This file is the app's: `ignibyte
//! make:action` wrote it once and never rewrites it. Its form, its routes and the
//! transaction it runs in are generated from `actions/retire_asset.action.toml`.

use laravel::validation::invalid;

use crate::actions::half::retire_asset::{Input, Rows};
use crate::models::User;

/// Writes what the action is for, and answers the path the visitor then goes to.
///
/// It runs in a transaction: what it writes is written together, or not at all
/// when it answers with an error. The rows are locked until it is done.
/// `invalid!(retire_asset => "…")` refuses at a field of the form, and
/// `invalid!(retire_asset => "…")` the whole of it. It may be run again when another
/// action got in its way, so it dispatches a job for what must happen once.
pub async fn run(_user: &User, _rows: Rows, _input: &Input) -> laravel::Result<String> {
    invalid!(retire_asset => "This cannot be done yet.");
}
