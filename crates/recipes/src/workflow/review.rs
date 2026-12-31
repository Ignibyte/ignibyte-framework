//! `ignibyte wf review`: somebody looks at what a run made, once its documents passed.
//!
//! A request is of one exact state: the run's attempt, its tree, its promise and the pages
//! a reader reads. A decision on any other is refused as stale. The law is
//! [`rustal_wf::inspection`]. Who decided is what was typed: the guard keeps an agent from
//! deciding on its own change, and nothing here proves who a person is.

use std::path::Path;

use rustal_wf::Event;
use rustal_wf::How;
use rustal_wf::Inspection;
use rustal_wf::Log;
use rustal_wf::Observation;
use rustal_wf::Phase;
use rustal_wf::Review;
use rustal_wf::Reviews;
use rustal_wf::Run;
use rustal_wf::Sight;
use rustal_wf::Standing;

use crate::error::Error;
use crate::product;
use crate::rules;
use crate::specs;
use crate::workflow::git;
use crate::workflow::git::Listing;
use crate::workflow::seen;
use crate::workflow::store;

/// What a plan's proof says when its spec asks for a review.
pub(super) const ASKS: &str = "asks:review";

/// What a proof that names a decision's line begins with.
const REVIEW: &str = "review:";

/// How a review is asked for.
const ASKING: &str = "`ignibyte wf review ask`";

/// What somebody decided.
#[derive(Debug)]
pub(crate) struct Given<'given> {
    /// The request.
    pub(crate) request: &'given str,
    /// Whether what was looked at is accepted.
    pub(crate) is_accepted: bool,
    /// Who decided.
    pub(crate) by: &'given str,
    /// How that is known.
    pub(crate) how: How,
    /// Why.
    pub(crate) because: &'given str,
}

/// The path, in the app, of the reviews of the run `name`.
pub(crate) fn path(name: &str) -> String {
    format!("{}/{name}.review.jsonl", store::RUNS)
}

/// The reviews of the run `name`; none when nobody asked for one.
///
/// # Errors
///
/// [`Error::Refused`] when the file is not what was written, and [`Error::Io`].
fn load(root: &Path, name: &str) -> Result<Reviews, Error> {
    held_text(&store::text(root, &path(name))?, name)
}

/// The reviews that `text`, of the run `name`, tells.
fn held_text(text: &str, name: &str) -> Result<Reviews, Error> {
    Reviews::read(text).map_err(|broken| {
        Error::Refused(format!("{} is not a run's reviews: {broken}", path(name)))
    })
}

/// What there is to look at of `run`, whose record is `log`, in the files `listing`.
fn sight(run: &Run, log: &Log, listing: &Listing) -> Sight<String> {
    Sight {
        run: run.name().to_owned(),
        base: run.base().to_owned(),
        attempt: log.attempt().to_string(),
        tree: run.tree().unwrap_or_default().to_owned(),
        promise: run.promise().unwrap_or_default().to_owned(),
        pages: listing.pages(),
    }
}

/// Refuses `phase` when nothing can be looked at yet, and an app or a spec that is not as
/// the run's phases passed on it. The files are listed.
fn ready(root: &Path, run: &Run, phase: Phase) -> Result<Listing, Error> {
    if phase != Phase::Complete {
        return Err(Error::Refused(format!(
            "a review is of what the documents passed on, and the run is at `{phase}`"
        )));
    }
    let listing = git::listing(root)?;
    let is_same = run.tree() == Some(listing.digest(rustal_wf::Counting::Now).as_str())
        && run.promise() == Some(specs::promise(root, run.name())?.hash.as_str());
    if is_same {
        Ok(listing)
    } else {
        Err(Error::Refused(
            "the app or its spec is not as the run's phases passed on it; put it back, or \
             `ignibyte wf reopen code --because <why>`"
                .to_owned(),
        ))
    }
}

/// Asks for a review of `run`, whose record is `log` and which is at `phase`, as the app
/// is now.
///
/// # Errors
///
/// [`Error::Refused`] before the documents passed, when the app is not as they passed on
/// it, when the run went on, or when this very state waits for a decision or was accepted;
/// and [`Error::Io`].
pub(super) fn ask(root: &Path, run: &Run, log: &Log, phase: Phase) -> Result<Vec<String>, Error> {
    let name = store::within(root, run.name(), log, |log| {
        let now = sight(run, log, &ready(root, run, phase)?);
        tested(root, run, log)?;
        let mut name = String::new();
        store::grow(root, &path(run.name()), |text| {
            let mut reviews = held_text(text, run.name())?;
            match reviews.inspection(&now) {
                Inspection::Waiting => {
                    return Err(Error::Refused(format!(
                        "this was asked for already, and waits: {}",
                        reviews.open().unwrap_or_default()
                    )));
                }
                Inspection::Accepted => {
                    return Err(Error::Refused("this was accepted already".to_owned()));
                }
                Inspection::Unasked | Inspection::Stale | Inspection::Refused => {}
            }
            let review = reviews.asking(now);
            if let Review::Asked { request, .. } = &review {
                name.clone_from(request);
            }
            added(&mut reviews, review)
        })?;
        Ok(name)
    })?;
    Ok(vec![
        format!(
            "asked for a review of `{}`, attempt {}: {name}",
            run.name(),
            log.attempt()
        ),
        "somebody else is to look at the change and at the pages of `docs/`, and then to say one \
         of:"
        .to_owned(),
        format!("  ignibyte wf review accept {name} --by <who> --because <why>"),
        format!("  ignibyte wf review refuse {name} --by <who> --because <why>"),
    ])
}

/// Adds `review` to `reviews`, and answers its line.
fn added(reviews: &mut Reviews, review: Review) -> Result<String, Error> {
    reviews
        .add(&rules::moment(), review)
        .map_err(|broken| Error::Refused(broken.to_string()))
}

/// Keeps what somebody decided of a request for a review of `run`, which is at `phase`.
///
/// # Errors
///
/// [`Error::Refused`] when the request is `stale`, of another state or attempt or not the
/// last, or is decided, or when nobody or no reason is named; and [`Error::Io`].
pub(super) fn decide(
    root: &Path,
    run: &Run,
    log: &Log,
    phase: Phase,
    given: &Given<'_>,
) -> Result<Vec<String>, Error> {
    if !product::says(given.by) || !product::says(given.because) {
        return Err(Error::Refused(
            "`by` and `because` are one line each that says something".to_owned(),
        ));
    }
    let stale = |why: &str| {
        Error::Refused(format!(
            "the request {} is stale: {why}; {ASKING} asks again, once the documents passed",
            given.request
        ))
    };
    let is_known = load(root, run.name())?
        .events()
        .iter()
        .any(|(_, one)| matches!(one, Review::Asked { request, .. } if request == given.request));
    if !is_known {
        return Err(Error::Refused(format!(
            "`{}` is no request for a review of `{}`; {ASKING} makes one",
            given.request,
            run.name()
        )));
    }
    if phase != Phase::Complete {
        return Err(stale("the run went back since"));
    }
    store::within(root, run.name(), log, |log| {
        let listing = ready(root, run, phase).map_err(|error| stale(&error.to_string()))?;
        let now = sight(run, log, &listing);
        store::grow(root, &path(run.name()), |text| {
            let mut reviews = held_text(text, run.name())?;
            if reviews.inspection(&now) == Inspection::Stale {
                return Err(stale("the attempt or the pages are others now"));
            }
            if reviews.open() != Some(given.request) {
                return Err(stale("it was decided, or another was asked for since"));
            }
            added(&mut reviews, given.review())
        })
    })?;
    let next = if given.is_accepted {
        "`ignibyte wf pass` completes the run"
    } else {
        "`ignibyte wf reopen code --because <why>`, or mend the pages and ask again"
    };
    Ok(vec![format!(
        "{}; {next}",
        decided(given.is_accepted, given.how)
    )])
}

impl Given<'_> {
    /// It as a line of the reviews.
    fn review(&self) -> Review {
        let (request, by) = (self.request.to_owned(), self.by.to_owned());
        let (how, because) = (self.how, self.because.to_owned());
        if self.is_accepted {
            Review::Accepted {
                request,
                by,
                how,
                because,
            }
        } else {
            Review::Refused {
                request,
                by,
                how,
                because,
            }
        }
    }
}

/// What a decision made in the way `how` shows, in words. A script's shows that nobody
/// looked, and a person's is their word for it.
fn decided(is_accepted: bool, how: How) -> String {
    let word = if is_accepted { "accepted" } else { "refused" };
    match how {
        How::Scripted => format!(
            "{word} by a script, which shows how a decision is kept, and not that anybody looked"
        ),
        How::Attested => {
            format!("{word} by the word of whoever is named, which nothing here proves")
        }
    }
}

/// Whether the plan that stands in `log` asked for a review.
fn is_promised(log: &Log) -> bool {
    let events = log.events().iter().rev();
    let plan = events
        .map(|(_, event)| event)
        .find_map(|event| match event {
            Event::Passed { phase, proofs, .. } if *phase == Phase::Plan => Some(proofs),
            _ => None,
        });
    plan.is_some_and(|proofs| proofs.iter().any(|one| one == ASKS))
}

/// The proof that `run` was looked at as `listing` has it, when its plan asked for that or
/// somebody did; none when nobody asked.
///
/// # Errors
///
/// [`Error::Refused`] saying what is missing, and when the reviews are not what was
/// written.
pub(super) fn proof(
    root: &Path,
    run: &Run,
    log: &Log,
    listing: &Listing,
) -> Result<Option<String>, Error> {
    let reviews = load(root, run.name())?;
    let why = match reviews.inspection(&sight(run, log, listing)) {
        Inspection::Accepted => {
            let line = reviews.last().unwrap_or_default();
            return Ok(Some(format!("{REVIEW}{line}")));
        }
        Inspection::Unasked if !is_promised(log) => return Ok(None),
        Inspection::Unasked => "the spec asks for a review, and nobody was asked".to_owned(),
        Inspection::Stale => {
            "the last review is stale: it is of another attempt, or of pages that changed"
                .to_owned()
        }
        Inspection::Waiting => format!(
            "the review {} was not decided",
            reviews.open().unwrap_or_default()
        ),
        Inspection::Refused => "the last review refused it".to_owned(),
    };
    Err(Error::Refused(format!("{why}; {ASKING}")))
}

/// What `status` says of the reviews of `run`, which is at `phase`; nothing when nobody
/// is to look.
pub(super) fn standing(root: &Path, run: &Run, log: &Log, phase: Phase) -> Vec<String> {
    if phase != Phase::Complete {
        return Vec::new();
    }
    let proof = git::listing(root).and_then(|listing| proof(root, run, log, &listing));
    let reviews = load(root, run.name()).unwrap_or_default();
    match (proof, reviews.events().last()) {
        (Ok(Some(_)), Some((_, Review::Accepted { how, .. }))) => {
            vec![format!("it was {}", decided(/* is_accepted */ true, *how))]
        }
        (Ok(_), _) => Vec::new(),
        (Err(error), _) => vec![error.to_string()],
    }
}

/// The proofs of the last pass of `phase` in `log` that begin with `kind`, without it.
fn named<'log>(log: &'log Log, phase: Phase, kind: &str) -> Vec<&'log str> {
    let events = log.events().iter().rev();
    let passed = events
        .map(|(_, event)| event)
        .find_map(|event| match event {
            Event::Passed {
                phase: of, proofs, ..
            } if *of == phase => Some(proofs),
            _ => None,
        });
    let proofs = passed.into_iter().flatten();
    proofs.filter_map(|one| one.strip_prefix(kind)).collect()
}

/// Whether `run` stands past its test.
fn is_tested(run: &Run) -> bool {
    match run.standing() {
        Standing::At(phase) => phase > Phase::Test,
        Standing::Completed => true,
        Standing::Abandoned => false,
    }
}

/// The round that the run of `log` stands on, with when it was kept and the hash of its
/// line, once that run passed test in the attempt it is in and was not given up. None for
/// one that did not, for one from before rounds were kept, and where the round in `folder`
/// is not the one its pass names.
///
/// # Errors
///
/// [`Error::Refused`] when the rounds do not read, and [`Error::Io`].
pub(crate) fn stood(
    folder: &Path,
    log: &Log,
) -> Result<Option<(String, String, Observation)>, Error> {
    let Some(run) = log.run() else {
        return Ok(None);
    };
    if !is_tested(run) || tested(folder, run, log).is_err() {
        return Ok(None);
    }
    let chain = seen::load(folder, run.name())?;
    let mut rounds = chain.events().iter().zip(chain.hashes()).rev();
    let last = rounds.find(|((_, one), _)| one.attempt == log.attempt());
    Ok(last.map(|((at, one), line)| (at.clone(), line.clone(), one.clone())))
}

/// What is wrong with the tests of each run in `folder` that passed on `tree` and names a
/// round which its file does not have: the run, the file, the line its pass names, and what
/// is there instead. Empty when no run passed on that tree, or each has its round.
///
/// # Errors
///
/// What [`store::load`] returns for any record.
pub(crate) fn unfounded(folder: &Path, tree: &str) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    for name in store::names(folder)? {
        let log = store::load(folder, &name)?;
        let Some(run) = log.run().filter(|run| run.tree() == Some(tree)) else {
            continue;
        };
        let lines = named(&log, Phase::Test, seen::SEEN);
        if !is_tested(run) || lines.is_empty() || tested(folder, run, &log).is_ok() {
            continue;
        }
        let path = seen::path(&name);
        let found = if folder.join(&path).exists() {
            instead(folder, &name, &log)
        } else {
            format!("{path} is not there")
        };
        out.push(format!(
            "the run `{name}` passed test on the line {} of {path}, for the tree {tree}, and \
             {found}; put the file back as it was committed",
            lines.join(", ")
        ));
    }
    Ok(out)
}

/// What the file of the rounds of the run `name` has where its pass of test names another.
fn instead(folder: &Path, name: &str, log: &Log) -> String {
    let chain = match seen::load(folder, name) {
        Ok(chain) => chain,
        Err(error) => return format!("that file does not hold it: {error}"),
    };
    let attempt = log.attempt();
    let mut rounds = chain.events().iter().zip(chain.hashes()).rev();
    rounds
        .find(|((_, one), _)| one.attempt == attempt)
        .map_or_else(
            || format!("that file has no round of the attempt {attempt}"),
            |((_, one), line)| {
                format!(
                    "the last round there of the attempt {attempt} is the line {line}, for the \
                     tree {} and the promise {}",
                    one.tree, one.promise
                )
            },
        )
}

/// Holds `run`, which passed test, to the round that pass names in the files of `folder`:
/// the last of its attempt, whole, on the tree code passed on. One that passed before
/// rounds were kept has none, and names none.
///
/// # Errors
///
/// [`Error::Refused`] when it is gone or another.
pub(super) fn tested(folder: &Path, run: &Run, log: &Log) -> Result<(), Error> {
    tested_on(folder, run, log, &named(log, Phase::Test, seen::SEEN))
}

/// [`tested`], of a pass that names the lines `lines`, which may not be written yet.
///
/// # Errors
///
/// [`Error::Refused`] when the last round is another, as when two ran at once.
pub(super) fn tested_on(folder: &Path, run: &Run, log: &Log, lines: &[&str]) -> Result<(), Error> {
    let chain = seen::load(folder, run.name())?;
    let attempt = log.attempt();
    let mut rounds = chain.events().iter().zip(chain.hashes()).rev();
    let last = rounds.find(|((_, one), _)| one.attempt == attempt);
    let is_so = match (last, lines) {
        (None, []) => true,
        (Some(((_, one), line)), [named]) => {
            line == named
                && one.is_whole()
                && run.tree() == Some(one.tree.as_str())
                && run.promise() == Some(one.promise.as_str())
        }
        _ => false,
    };
    if is_so {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "{} has not the tests that the run `{}` passed on; put the file back, or `ignibyte wf \
         reopen code --because <why>`",
        seen::path(run.name()),
        run.name()
    )))
}

/// Holds what stands beside the records in `folder` to being whole, of each of `runs`.
///
/// # Errors
///
/// [`Error::Refused`] naming the file that is not what was written.
pub(super) fn whole(folder: &Path, runs: &[Run]) -> Result<(), Error> {
    for run in runs {
        load(folder, run.name())?;
        seen::load(folder, run.name())?;
    }
    Ok(())
}

/// Holds a commit whose files are `listing`, and whose records are in `folder`, to what
/// stands beside the record `log` of its run `run`: its tests, and an acceptance of these
/// very pages where one was asked for.
///
/// # Errors
///
/// [`Error::Refused`] saying what does not hold.
pub(super) fn held(folder: &Path, run: &Run, log: &Log, listing: &Listing) -> Result<(), Error> {
    tested(folder, run, log)?;
    let found = proof(folder, run, log, listing)?;
    let found: Vec<&str> = found
        .iter()
        .filter_map(|one| one.strip_prefix(REVIEW))
        .collect();
    if named(log, Phase::Complete, REVIEW) == found {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "{} has not the review that the run `{}` completed on",
        path(run.name()),
        run.name()
    )))
}
