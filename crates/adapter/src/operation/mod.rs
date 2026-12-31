//! What each request does.

mod build;
mod check;
mod create;
mod discover;
mod scaffold;
mod starter;
mod workflow;

use std::path::Path;

use crate::fault::Fault;
use crate::report::Effect;
use crate::report::Report;
use crate::report::Response;
use crate::request;
use crate::request::Operation;
use crate::request::Request;
use crate::request::usage;
use crate::tree::Tree;

/// Does what `bytes`, one `ignibyte.request/1`, asks for, by the releases in the folder
/// `prefix`, and tells what came of it. There is an answer to anything.
#[must_use]
pub fn answer(prefix: &Path, bytes: &[u8]) -> Response {
    let told = request::told(bytes);
    let mut report = Report::new();
    let done = Request::read(bytes).and_then(|(request, operation)| {
        let work = match operation {
            Operation::Discover => discover::run,
            Operation::Create => create::run,
            Operation::Scaffold => scaffold::run,
            Operation::Build => build::run,
            Operation::Check => check::run,
            Operation::Workflow => workflow::run,
        };
        work(prefix, &request, &mut report)
    });
    report.answer(told, done)
}

/// The field `name`, which the request was held to have.
fn needed<'given, T: ?Sized>(field: Option<&'given T>, name: &str) -> Result<&'given T, Fault> {
    field.ok_or_else(|| usage(format!("`{name}` is needed")))
}

/// Which of the project's own files a program changed: `before` it ran, and now. When none did,
/// the report says that it read alone.
fn changed(
    before: &Tree,
    root: &Path,
    effect: Effect,
    report: &mut Report,
) -> Result<Vec<String>, Fault> {
    let changed = before.changed(&Tree::of(root)?);
    if changed.is_empty() {
        report.settle(effect);
    }
    Ok(changed)
}
