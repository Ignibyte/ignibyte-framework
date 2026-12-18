//! The action `ReportFault`: A fault is reported, and the asset goes to repair. This file is the app's: `ignibyte
//! make:action` wrote it once and never rewrites it. Its form, its routes and the
//! transaction it runs in are generated from `actions/report_fault.action.toml`.

use laravel::validation::invalid;

use crate::actions::half::report_fault::{Input, Rows};
use crate::models::User;

/// Writes what the action is for, and answers the path the visitor then goes to.
///
/// It runs in a transaction: what it writes is written together, or not at all
/// when it answers with an error. The rows are locked until it is done.
/// `invalid!(asset_id => "…")` refuses at a field of the form, and
/// `invalid!(report_fault => "…")` the whole of it. It may be run again when another
/// action got in its way, so it dispatches a job for what must happen once.
pub async fn run(_user: &User, _rows: Rows, _input: &Input) -> laravel::Result<String> {
    invalid!(report_fault => "This cannot be done yet.");
}
