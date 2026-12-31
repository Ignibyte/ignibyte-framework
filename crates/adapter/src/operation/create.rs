//! A new app, made by the release that is named and recorded with it.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use ignibyte_pair::resolve;
use ignibyte_project::Asked;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::host;
use ignibyte_project::read;
use ignibyte_project::record;
use serde_json::json;

use crate::fault::Fault;
use crate::fault::Word;
use crate::operation::discover;
use crate::operation::needed;
use crate::operation::starter;
use crate::report::Effect;
use crate::report::Report;
use crate::request::Request;
use crate::request::usage;
use crate::run;
use crate::site;
use crate::surroundings::Surroundings;

/// `create`.
pub(super) fn run(prefix: &Path, request: &Request, report: &mut Report) -> Result<(), Fault> {
    let engine = needed(request.engine.as_deref(), "engine")?;
    let into = needed(request.into.as_deref(), "into")?;
    let name = needed(request.name.as_deref(), "name")?;
    let release = needed(request.release.as_deref(), "release")?;
    site::ours(engine)?;
    let is_name = name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !is_name {
        return Err(usage(
            "`name` is the app's folder and package: lower-case letters, digits and `-`, a letter \
             first",
        ));
    }
    let is_offline = request.offline.unwrap_or_default();
    if is_offline && request.starter.is_none() {
        return Err(usage(
            "`offline` needs a `starter`: without one the release fetches it; give a checkout of \
             it, or leave `offline` out",
        ));
    }
    // It holds the release to a project that is there already, too.
    let pair = resolve(prefix, into, Some(release), Some(engine))?;
    outside(&pair.folder, prefix)?;
    let root = pair.folder.join(name);
    vacant(&root)?;
    let mut arguments = vec!["new".to_owned(), name.to_owned()];
    if let Some(starter) = &request.starter {
        let starter = starter
            .to_str()
            .filter(|_| starter.is_dir())
            .ok_or_else(|| usage(format!("{} is no folder", starter.display())))?;
        starter::held(Path::new(starter))?;
        arguments.extend(["--starter".to_owned(), starter.to_owned()]);
    }
    let surroundings = Surroundings::of(is_offline, &root);
    surroundings.compiler(&pair.folder, report)?;
    surroundings.node(&pair.folder, report)?;
    let effect = report.effect();
    let ran = site::generator(
        &pair,
        &arguments,
        &surroundings,
        report,
        Effect::Written,
        run::whole,
    )?;
    if !ran.is_good() {
        let left = match fs::symlink_metadata(&root) {
            Ok(_) => format!("what was made is kept at {}; look at it", root.display()),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                report.settle(effect);
                "nothing of it was left".to_owned()
            }
            Err(error) => format!("{} cannot be looked at: {error}", root.display()),
        };
        return Err(Fault::new(
            Word::Failed,
            format!("the release did not make the app; {left}"),
        ));
    }
    let programs: Vec<_> = pair
        .release
        .programs()
        .into_iter()
        .map(|(name, path)| (name.to_owned(), path))
        .collect();
    let asked = Asked {
        start: &root,
        known: &site::known(prefix)?,
        engines: &[engine.to_owned()],
        root: None,
        tools: &programs,
        target: &host(),
    };
    let reading = record(&asked, &pair.release.known).map_err(|refusal| {
        Fault::new(
            Word::UnrecordedAfter,
            format!(
                "the app is made and kept at {}, and its record was refused: {refusal}",
                root.display()
            ),
        )
    })?;
    report.of(&reading);
    report.result(json!({
        "root": reading.root,
        "lock": site::lock(&reading.root, &pair.release.known, &reading),
        "hooks": discover::hooks(&reading.root),
    }));
    Ok(())
}

/// Refuses the folder `into` inside a project, sound or not.
fn outside(into: &Path, prefix: &Path) -> Result<(), Fault> {
    let refusal = match site::reading(into, &site::known(prefix)?, read) {
        Ok(reading) => Refusal::new(
            Its::Ambiguous,
            format!(
                "{} is in the project {}; make the app beside it",
                into.display(),
                reading.root.display()
            ),
        ),
        Err(refusal) if refusal.word() == Its::NoProject => return Ok(()),
        Err(refusal) if refusal.word() == Its::Unrecorded => Refusal::new(
            Its::Ambiguous,
            format!("{} is in a project; make the app beside it", into.display()),
        ),
        Err(refusal) => refusal,
    };
    Err(refusal.into())
}

/// Refuses a new app at `root` when anything has that name, a link that leads nowhere too.
fn vacant(root: &Path) -> Result<(), Refusal> {
    match fs::symlink_metadata(root) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Refusal::io("look at", root)(error)),
        Ok(_) => Err(Refusal::new(
            Its::Exists,
            format!(
                "{} is there, and is not written over; choose another name",
                root.display()
            ),
        )),
    }
}
