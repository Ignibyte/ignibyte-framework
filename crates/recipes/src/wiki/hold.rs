//! `ignibyte wiki revise`, and what an app that has a revision is held to: the revision,
//! its page and the guides are those of the app as it is.

use std::collections::BTreeSet;
use std::path::Path;

use rustal_wf::Counting;
use rustal_wf::Phase;
use rustal_wf::Standing;

use crate::catalog::Kind;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::error::Error;
use crate::guide;
use crate::guide::Membership;
use crate::guide::Stray;
use crate::product;
use crate::wiki::revision::Model;
use crate::wiki::revision::Revision;
use crate::wiki::rules;
use crate::workflow::git;
use crate::workflow::store;

/// The revision's path in the app.
pub(crate) const FILE: &str = "docs/wiki/revision.jsonl";

/// The path of its page.
const RULES: &str = "docs/wiki/rules.md";

/// The folders of an app that a revision and its guides are made of, and stand in.
pub(crate) const FOLDERS: [&str; 5] = ["docs", "entities", "guides", "product", "tests/product"];

/// What an app had where it comes from, which it may not lose unsaid.
#[derive(Debug, Default)]
pub(crate) struct Was {
    /// Whether it had a revision.
    has_revision: bool,
    /// What its guides told.
    guides: BTreeSet<Membership>,
    /// Its scenarios, by `<capability>/<id>`.
    scenarios: BTreeSet<String>,
}

impl Was {
    /// What the commit `commit` of the app at `root` had; nothing when there is none.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when git fails.
    pub(crate) fn of(root: &Path, commit: Option<&str>) -> Result<Self, Error> {
        let Some(commit) = commit else {
            return Ok(Self::default());
        };
        let files = git::files(root, commit, &["docs/wiki"])?;
        Ok(Self {
            has_revision: files.iter().any(|path| path == FILE),
            guides: guide::told_in(root, commit)?,
            scenarios: product::scenarios_in(root, commit)?,
        })
    }

    /// What the app on disk at `root` comes from: the open run's base, or the last commit.
    ///
    /// # Errors
    ///
    /// What the records and git return.
    fn here(root: &Path) -> Result<Self, Error> {
        let from = match store::open(root)? {
            Some((run, _)) => Some(run.base().to_owned()),
            None => git::commit(root)?,
        };
        Self::of(root, from.as_deref())
    }
}

/// `ignibyte wiki revise`: writes the revision, its page and the regions of the guides.
/// With `is_check` it writes nothing.
///
/// # Errors
///
/// [`Error::Refused`] saying what does not resolve, was not shown or was edited, and with
/// `is_check` what is behind; what was there then stays. [`Error::Io`].
pub(crate) fn revise(root: &Path, is_check: bool) -> Result<Vec<String>, Error> {
    let tree = git::tree(root)?;
    if is_check {
        let id = current(root, &tree, &Was::here(root)?)
            .map_err(|error| beside(root, error, Stray::said))?;
        return Ok(vec![format!("the wiki's revision is {id}")]);
    }
    let revision = Revision::new(root, &tree)?;
    let plan: Vec<Planned> = texts(root, &revision)
        .map_err(|error| beside(root, error, Stray::said))?
        .into_iter()
        .map(|(path, text)| Planned {
            path,
            kind: Kind::Generated,
            recipe: guide::RECIPE.to_owned(),
            text,
            region: None,
            anchor: None,
        })
        .collect();
    let mut out = engine::apply(root, &plan, Mode::Write)?;
    out.push(format!("the wiki's revision is {}", revision.id));
    Ok(out)
}

/// `error`, why the app in `folder` is refused, and beside it each example there of a
/// scenario that the product has not, as `tell` tells it.
fn beside(folder: &Path, error: Error, tell: impl Fn(&Stray) -> String) -> Error {
    match (error, guide::strays(folder)) {
        (Error::Refused(why), Ok(strays)) => {
            let told = strays.iter().map(|one| format!("\n  {}", tell(one)));
            Error::Refused(format!("{why}{}", told.collect::<String>()))
        }
        (error, _) => error,
    }
}

/// Holds the app in `folder`, whose tree is `tree`, to its revision and its guides. One
/// that has neither, and `was` without them where it comes from, is held to nothing.
///
/// # Errors
///
/// [`Error::Refused`] saying what is gone, behind, edited, or not shown, in words that a
/// record may keep.
pub(crate) fn held(folder: &Path, tree: &str, was: &Was) -> Result<(), Error> {
    stands(folder, tree, was).map_err(|error| beside(folder, error, |one| one.kept(&was.scenarios)))
}

/// [`held`], but for the examples of what the product has not.
fn stands(folder: &Path, tree: &str, was: &Was) -> Result<(), Error> {
    let is_kept = was.has_revision
        || !was.guides.is_empty()
        || folder.join(FILE).exists()
        || folder.join(RULES).exists()
        || guide::any(folder)?;
    if is_kept {
        current(folder, tree, was)?;
    }
    Ok(())
}

/// [`held`], of the app on disk at `root`.
///
/// # Errors
///
/// What [`held`] and git return.
pub(crate) fn held_here(root: &Path) -> Result<(), Error> {
    let tree = git::listing(root)?.digest(Counting::Now);
    held(root, &tree, &Was::here(root)?)
}

/// The examples in the guides of the app on disk at `root` of a scenario that the product
/// has not: what a record may keep of each, and what is said of it.
///
/// # Errors
///
/// What the records, git and the product return.
pub(crate) fn strays_here(root: &Path) -> Result<Vec<(String, String)>, Error> {
    let strays = guide::strays(root)?;
    if strays.is_empty() {
        return Ok(Vec::new());
    }
    let had = Was::here(root)?.scenarios;
    Ok(strays
        .iter()
        .map(|one| (one.kept(&had), one.said()))
        .collect())
}

/// [`held_here`], as `ignibyte check` and `ignibyte wiki check` ask it: while the open run
/// is before its documents, the tests of its tree are still to come, so what is behind is
/// told and refuses nothing.
///
/// # Errors
///
/// What [`held_here`] returns.
pub(crate) fn told(root: &Path) -> Result<Vec<String>, Error> {
    let open = store::open(root)?.map(|(run, _)| run.standing());
    let is_early = matches!(open, Some(Standing::At(phase)) if phase < Phase::Document);
    let tree = git::tree(root)?;
    let held = stands(root, &tree, &Was::here(root)?);
    match held.map_err(|error| beside(root, error, Stray::said)) {
        Err(Error::Refused(why)) if is_early => Ok(vec![format!(
            "to do at `document`, which waits for it: {why}"
        )]),
        other => other.map(|()| Vec::new()),
    }
}

/// The name of the revision of the app in `folder`, whose tree is `tree`, once the files
/// there are that revision's.
fn current(folder: &Path, tree: &str, was: &Was) -> Result<String, Error> {
    let fault = |why: &str| {
        Error::Refused(format!(
            "the wiki's revision does not hold:\n  {why}\n  `ignibyte wiki revise` writes it once \
             the tests have passed on the app as it is"
        ))
    };
    let kept = engine::read(&folder.join(FILE))?;
    let model = Model::new(folder).map_err(|error| fault(&error.to_string()))?;
    let mut why = match &kept {
        Some(text) => model.moved(text),
        None => vec![format!("missing {FILE}")],
    };
    why.extend(guide::lost(folder, &model, &was.guides)?);
    let revision = match Revision::shown(folder, tree, model) {
        Ok(revision) => revision,
        Err(error) => {
            why.extend(guide::orphans(folder)?);
            why.push(error.to_string());
            return Err(fault(&why.join("\n  ")));
        }
    };
    for (path, text) in texts(folder, &revision)? {
        let now = engine::read(&folder.join(&path))?;
        if now.as_deref() != Some(&text) {
            why.push(match now {
                Some(_) => format!("stale {path}"),
                None if path == FILE => continue,
                None => format!("missing {path}"),
            });
        }
    }
    if why.is_empty() {
        Ok(revision.id)
    } else {
        Err(fault(&why.join("\n  ")))
    }
}

/// Each file that is made of `revision` in the app in `folder`, with its text.
fn texts(folder: &Path, revision: &Revision) -> Result<Vec<(String, String)>, Error> {
    let mut out = vec![
        (FILE.to_owned(), revision.text.clone()),
        (RULES.to_owned(), rules::page(revision)),
    ];
    out.extend(guide::pages(folder, revision)?);
    Ok(out)
}
