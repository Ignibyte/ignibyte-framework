//! `ignibyte vibe likeness`: each page made from a draft, held to its draft.
//!
//! The two are drawn in one browser and measured there: the draft as it is,
//! with the app's stylesheet, and the page as the app serves it, on the
//! scenarios' database. What is alike, and how far a thing may
//! stand from its place, is [`ignibyte_vibe::likeness`]'s to say.
//!
//! The programs that draw and measure are in this binary, and are written
//! into the app's [`FOLDER`] afresh on every run: none of them is a file of
//! the app's.

use std::fs;
use std::path::Path;

use ignibyte_vibe::likeness;
use ignibyte_vibe::likeness::Drawing;
use rustal_wf::digest;
use serde::Deserialize;
use serde::Serialize;

use crate::engine;
use crate::error::Error;
use crate::page;
use crate::page::Drafted;
use crate::role::Access;
use crate::scenarios;
use crate::tool;
use crate::vibe;

/// Where the two are drawn, and where their pictures are left. It is cargo's
/// folder, which git ignores.
const FOLDER: &str = "target/likeness";

/// What the browser writes there.
const MEASURED: &str = "target/likeness/measured.json";

/// The programs, by their names there.
const HARNESS: [(&str, &str); 5] = [
    ("app.ts", scenarios::APP),
    ("draw.css", include_str!("likeness/draw.css")),
    ("measure.ts", include_str!("likeness/measure.ts")),
    ("tsconfig.json", include_str!("likeness/tsconfig.json")),
    ("vite.config.ts", include_str!("likeness/vite.config.ts")),
];

/// A page the browser is asked to draw beside its draft.
#[derive(Debug, Serialize)]
struct Asked<'page> {
    /// The page's name.
    name: &'page str,
    /// Its address.
    path: &'page str,
    /// Whether a user opens it, or a guest.
    signed_in: bool,
    /// The role of that user; none for a page any user may open.
    role: Option<&'page str>,
}

/// A page and its draft, as the browser drew them.
#[derive(Debug, Deserialize)]
struct Likeness {
    /// The page's name.
    name: String,
    /// Its draft.
    draft: Drawing,
    /// The page.
    page: Drawing,
}

/// Holds the page `name`, or every page whose spec has `vibe`, to its draft,
/// in the app at `root`.
///
/// # Errors
///
/// [`Error::Refused`] when the page `name` was not made from a draft, and
/// when the two cannot be built or opened; [`Error::Unlike`] with each way a
/// page is not like its draft, a draft that is gone or is another among them.
pub(crate) fn run(root: &Path, name: Option<&str>) -> Result<Vec<String>, Error> {
    let mut pages = page::drafted(root)?;
    if let Some(name) = name {
        pages.retain(|page| page.name == name);
        if pages.is_empty() {
            return Err(Error::Refused(format!(
                "no page `{name}` was made from a draft; `ignibyte make:page {name} --vibe` makes \
                 one"
            )));
        }
    }
    if pages.is_empty() {
        return Ok(vec![
            "no page of the app's was made from a draft".to_owned(),
        ]);
    }
    let mut faults = Vec::new();
    let mut drafts = Vec::new();
    for page in &pages {
        let name = &page.name;
        let path = vibe::path(name);
        match engine::read(&root.join(&path))? {
            None => faults.push(format!(
                "{name}: its draft `{path}` is gone; put it back, or take `vibe` out of the \
                 page's spec once the page is no longer held to it"
            )),
            Some(text) if digest(&text) != page.stamp => faults.push(format!(
                "{name}: `{path}` is not the draft the page was made from; run `ignibyte make:page \
                 {name} --vibe`, which makes it again"
            )),
            Some(text) => drafts.push((page, text)),
        }
    }
    let mut lines = Vec::new();
    if !drafts.is_empty() {
        for one in drawn(root, &drafts)? {
            let Likeness { name, draft, page } = one;
            let found = likeness::unlike(&draft, &page);
            let pictures = format!("{FOLDER}/{name}.draft.png and {name}.page.png");
            if found.is_empty() {
                lines.push(format!(
                    "{name}: like its draft, {} words and {} parts; see {pictures}",
                    page.words.len(),
                    page.parts.len()
                ));
            } else {
                faults.extend(found.iter().map(|fault| format!("{name}: {fault}")));
                faults.push(format!("{name}: see {pictures}"));
            }
        }
    }
    if faults.is_empty() {
        Ok(lines)
    } else {
        Err(Error::Unlike(faults))
    }
}

/// Opens each page of `drafts`, and its draft, whose text is beside it.
///
/// # Errors
///
/// [`Error::Io`] when the harness cannot be written, what [`tool::run`] and
/// [`scenarios::ready`] return, and [`Error::Refused`] when the browser did not measure each.
fn drawn(root: &Path, drafts: &[(&Drafted, String)]) -> Result<Vec<Likeness>, Error> {
    let home = root.join(FOLDER);
    let held = home.join("drafts");
    if home.exists() {
        fs::remove_dir_all(&home).map_err(Error::io(format!("empty {FOLDER}")))?;
    }
    fs::create_dir_all(&held).map_err(Error::io(format!("make {FOLDER}")))?;
    let write = |path: &Path, text: &str| {
        fs::write(path, text).map_err(Error::io(format!("write {}", path.display())))
    };
    for (file, text) in HARNESS {
        write(&home.join(file), text)?;
    }
    for (page, text) in drafts {
        let path = held.join(format!("{}.html", page.name));
        write(&path, &ignibyte_vibe::drawable(text))?;
    }
    let asked: Vec<Asked<'_>> = drafts
        .iter()
        .map(|(page, _)| Asked {
            name: &page.name,
            path: &page.path,
            signed_in: page.access != Access::Anyone,
            role: page.access.roles().first().map(String::as_str),
        })
        .collect();
    let asked = serde_json::to_string(&asked)
        .map_err(|error| Error::Refused(format!("the pages cannot be written down: {error}")))?;
    write(&home.join("asked.json"), &asked)?;
    let ready = scenarios::ready(root)?;
    let config = format!("{FOLDER}/vite.config.ts");
    tool::run(
        root,
        "npx",
        &["--no-install", "vp", "build", "--config", &config],
        &[],
    )?;
    let program = format!("{FOLDER}/measure.ts");
    tool::run(root, "node", &[&program], &ready.environment())?;
    let text = engine::read(&root.join(MEASURED))?.unwrap_or_default();
    let measured: Vec<Likeness> = serde_json::from_str(&text)
        .map_err(|error| Error::Refused(format!("`{MEASURED}` cannot be read: {error}")))?;
    let same = measured
        .iter()
        .map(|one| one.name.as_str())
        .eq(drafts.iter().map(|(page, _)| page.name.as_str()));
    if same {
        Ok(measured)
    } else {
        Err(Error::Refused(format!(
            "`{MEASURED}` does not hold each page that was to be drawn"
        )))
    }
}
