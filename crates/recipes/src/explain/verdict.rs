//! How the pages of an app on disk stand: what the sections owe, and which of
//! the files a run changed a section must explain.

use std::path::Path;

use crate::error::Error;
use crate::explain::hold;
use crate::explain::judge::Owed;
use crate::explain::state::State;

/// How the pages of an app stand.
#[derive(Debug, Default)]
pub(crate) struct Verdict {
    /// What is owed, in the order of the pages.
    pub(crate) owed: Vec<Owed>,
    /// Each file the run changed that a page must explain, as a pass keeps it.
    pub(crate) owes: Vec<String>,
    /// The sections given something new to say, each with its files.
    pub(crate) rewritten: Vec<String>,
    /// How many sections name a file.
    pub(super) sections: usize,
    /// How many pages have one.
    pub(super) pages: usize,
    /// How many files a page may explain and none does.
    pub(super) left: usize,
}

impl Verdict {
    /// The lines that say what is owed; none when nothing is.
    pub(crate) fn lines(&self) -> Vec<String> {
        self.owed.iter().flat_map(Owed::lines).collect()
    }
}

/// Which files are asked of the recipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth {
    /// Every one that changed: what a pass and a check need.
    Whole,
    /// Those no section names, and of them those not asked before: a hook runs
    /// after every call, and the recipes' plan takes seconds.
    Quick,
}

/// How the pages stand, once what they say is kept.
///
/// # Errors
///
/// What git, the specs and the records return.
pub(crate) fn verdict(root: &Path, depth: Depth) -> Result<Verdict, Error> {
    let state = State::new(root)?;
    let moments = state.moments();
    let case = state.case(&moments);
    let mut owed = case.owed();
    if depth == Depth::Whole {
        owed.extend(state.generated(root)?);
    }
    let asked = if state.asks {
        state.written(root, depth)?
    } else {
        Vec::new()
    };
    owed.extend(case.bare(&asked));
    let pages = state
        .now
        .pages
        .iter()
        .filter(|page| !page.sections.is_empty())
        .count();
    Ok(Verdict {
        owed,
        owes: asked.iter().map(|path| hold::owes(path)).collect(),
        rewritten: case.rewritten(),
        sections: state.now.sections().count(),
        pages,
        left: state
            .now
            .files
            .keys()
            .filter(|path| !state.now.explains(path))
            .count(),
    })
}
