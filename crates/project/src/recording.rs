//! Records a project once, and takes a changed lock when someone means to.

use std::fs;
use std::path::Path;

use crate::marks::Engines;
use crate::marks::Look;
use crate::project;
use crate::project::PATH;
use crate::project::Project;
use crate::provider;
use crate::provider::Known;
use crate::provider::Place;
use crate::reading;
use crate::reading::Asked;
use crate::reading::Proven;
use crate::reading::Reading;
use crate::reading::Used;
use crate::refusal::Refusal;
use crate::refusal::Word;
use crate::safe;
use crate::write;

/// What a record would write, and what it would answer.
struct Plan {
    project: Project,
    text: String,
    is_hashed: bool,
    tools: Vec<Used>,
    engines: Vec<String>,
}

/// Records the project at `asked.start` as one of `chosen`, and answers as
/// [`read`](crate::read) does. It is judged by the marks of the catalog, of `chosen` and of every
/// release in `asked.known`.
///
/// # Errors
///
/// A [`Refusal`]. But for one that comes of another writer in the same moment, nothing in the
/// project was touched.
pub fn record(asked: &Asked<'_>, chosen: &Known) -> Result<Reading, Refusal> {
    let mut known = asked.known.to_vec();
    known.push(chosen.clone());
    let start = fs::canonicalize(asked.start).map_err(Refusal::io("find", asked.start))?;
    if !start.is_dir() {
        return Err(Refusal::new(
            Word::UnsafePath,
            format!("{} is not a folder", start.display()),
        ));
    }
    let id = project::draw()?;
    let planned = plan(&start, asked, chosen, &known, &id)?;
    write::create(&start, planned.text.as_bytes(), || {
        if plan(&start, asked, chosen, &known, &id)?.text == planned.text {
            Ok(())
        } else {
            Err(moved())
        }
    })?;
    let proven = Proven {
        root: start,
        bytes: planned.text.into_bytes(),
        project: planned.project,
        known: chosen,
        engines: planned.engines,
    };
    Ok(reading::answer(proven, planned.is_hashed, planned.tools))
}

/// What would be written of the project at `start`, with the id `id`. It writes nothing.
fn plan(
    start: &Path,
    asked: &Asked<'_>,
    chosen: &Known,
    known: &[Known],
    id: &str,
) -> Result<Plan, Refusal> {
    let engine = &chosen.provider.engine;
    if let Some(other) = reading::agreed(asked.engines)?
        && other != engine
    {
        return Err(Refusal::new(
            Word::EngineDiffers,
            format!(
                "`{}` was asked for, and the release given is of `{engine}`; ask for one",
                other.escape_debug()
            ),
        ));
    }
    let known = provider::each_once(known)?;
    let engines = Engines::of(&known)?;
    let mut look = Look::at(start, &engines)?;
    if look.is_recorded {
        return Err(Refusal::new(
            Word::Exists,
            format!(
                "{} is recorded; read it, for a project is recorded once",
                start.display()
            ),
        ));
    }
    look.safe()?;
    reading::alone(start, &engines)?;
    match look.engine(start)? {
        Some(its) if its == engine => {}
        Some(its) => {
            return Err(Refusal::new(
                Word::EngineDiffers,
                format!(
                    "{} is of `{its}` by its marks, and the release given is of `{engine}`; give \
                     the release that made it",
                    start.display()
                ),
            ));
        }
        // What a provider leaves whose new project is an empty folder.
        None if is_empty(start)? => {}
        None => {
            return Err(Refusal::new(
                Word::NoProject,
                format!(
                    "{} is not empty, and has no mark of `{engine}`; record what that engine made",
                    start.display()
                ),
            ));
        }
    }
    let now = reading::lock_now(chosen, start, asked.root)?;
    let is_hashed = now.is_some();
    let sha256 = match now {
        Some(now) => {
            if let Some(its) = &chosen.provider.lock.sha256
                && *its != now
            {
                return Err(Refusal::new(
                    Word::LockDiffers,
                    format!("the release's lock is {now}, and its document says {its}; restore it"),
                ));
            }
            now
        }
        None => chosen.provider.lock.sha256.clone().unwrap_or_default(),
    };
    let tools = reading::used(chosen, asked)?;
    let project = Project::of(chosen, id.to_owned(), sha256);
    Ok(Plan {
        text: project.to_text()?,
        project,
        is_hashed,
        tools,
        engines: engines.names(),
    })
}

/// Whether the folder `path` holds nothing but what an interrupted record left.
fn is_empty(path: &Path) -> Result<bool, Refusal> {
    for entry in fs::read_dir(path).map_err(Refusal::io("read", path))? {
        if entry.map_err(Refusal::io("read", path))?.file_name() != project::FOLDER {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Takes the lock there is now for the project of `asked.start`, whose file was reviewed as
/// `was`, the SHA-256 of its bytes. The one value changes, and no other byte of the file.
/// Answers whether anything was written, beside what [`read`](crate::read) answers.
///
/// # Errors
///
/// A [`Refusal`], and then nothing was written: `changed` when the file is not what was reviewed, or it or the lock changed
/// meanwhile; and all that [`read`](crate::read) refuses but `lock-differs`.
pub fn relock(asked: &Asked<'_>, was: &str) -> Result<(Reading, bool), Refusal> {
    let mut proven = reading::prove(asked.start, asked.known, asked.engines)?;
    if safe::sha256(&proven.bytes) != was {
        return Err(Refusal::new(
            Word::Changed,
            format!(
                "`{PATH}` is {}, and {} was reviewed; read it again, and review what changed",
                safe::sha256(&proven.bytes),
                was.escape_debug()
            ),
        ));
    }
    if proven.known.provider.lock.at == Place::Provider {
        return Err(Refusal::new(
            Word::Usage,
            "the lock is the release's, and changes with the release alone",
        ));
    }
    let now = || reading::lock_now(proven.known, &proven.root, asked.root);
    let taken = now()?.unwrap_or_default();
    // A wrong tool is refused before anything is written, not after.
    let tools = reading::used(proven.known, asked)?;
    let recorded = &proven.project.lock.sha256;
    let is_new = taken != *recorded;
    if is_new {
        let text = changed(&proven.bytes, &proven.project, &taken)?;
        write::replace(&proven.root, &proven.bytes, text.as_bytes(), || {
            let again = reading::prove(&proven.root, asked.known, asked.engines)?;
            if again.bytes == proven.bytes && now()?.as_deref() == Some(taken.as_str()) {
                Ok(())
            } else {
                Err(moved())
            }
        })?;
        proven.project.lock.sha256 = taken;
        proven.bytes = text.into_bytes();
    }
    let is_hashed = true;
    Ok((reading::answer(proven, is_hashed, tools), is_new))
}

/// The file `bytes` of `project` with the lock's hash `taken`, every other byte as it was.
fn changed(bytes: &[u8], project: &Project, taken: &str) -> Result<String, Refusal> {
    let text = String::from_utf8_lossy(bytes).replace(&project.lock.sha256, taken);
    let mut wanted = project.clone();
    taken.clone_into(&mut wanted.lock.sha256);
    if Project::from_bytes(text.as_bytes())? == wanted {
        Ok(text)
    } else {
        Err(Refusal::new(
            Word::Malformed,
            format!("the lock's hash is not written once and plainly in `{PATH}`; restore it"),
        ))
    }
}

/// The refusal of a project that changed under a writer.
fn moved() -> Refusal {
    Refusal::new(
        Word::Changed,
        "the project changed while it was written; nothing was put in place, so read it again",
    )
}
