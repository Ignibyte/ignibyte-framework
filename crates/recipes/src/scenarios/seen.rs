//! What a scenario showed: Playwright's own report, read once and then deleted. A failure's
//! words, which may hold what a page held, are left where the run printed them.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use rustal_wf::Tried;
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::Chosen;
use crate::engine;
use crate::error::Error;
use crate::workflow::git;

/// The reporters of a run: the one that prints, and the one that is read.
pub(super) const REPORTERS: [&str; 1] = ["--reporter=list,json"];

/// The variable that names the second one's file.
pub(super) const FILE: &str = "PLAYWRIGHT_JSON_OUTPUT_FILE";

/// What a scenario's file ends in.
const SPEC: &str = ".spec.ts";

/// What follows the last step of a run that passed.
const ENDED: &str = "a run ended as `passed`";

/// What the runner calls a test that passed.
const PASSED: &str = "passed";

/// Where a run's report is written.
#[derive(Debug)]
pub(super) struct Report {
    /// The file.
    file: PathBuf,
    /// It, as the environment has it.
    path: String,
}

/// The report's outermost part.
#[derive(Debug, Deserialize)]
struct Whole {
    /// Each file.
    suites: Vec<File>,
}

/// A file. What its tests say of their own place is where `test` was called, which for each
/// scenario is the helper they share.
#[derive(Debug, Deserialize)]
struct File {
    /// Its path, from the folder of the scenarios.
    file: String,
    /// What is in it.
    #[serde(flatten)]
    suite: Suite,
}

/// What is in a file, or in a group of one.
#[derive(Debug, Deserialize)]
struct Suite {
    /// Its groups.
    #[serde(default)]
    suites: Vec<Self>,
    /// Its tests.
    #[serde(default)]
    specs: Vec<Spec>,
}

/// A test, as its file has it.
#[derive(Debug, Deserialize)]
struct Spec {
    /// Its name.
    title: String,
    /// Each time it was asked for.
    tests: Vec<Test>,
}

/// One time a test was asked for.
#[derive(Debug, Deserialize)]
struct Test {
    /// Each time it ran.
    results: Vec<Ran>,
}

/// One run of a test.
#[derive(Debug, Deserialize)]
struct Ran {
    /// The runner's word for how it ended.
    status: String,
    /// Its steps.
    #[serde(default)]
    steps: Vec<Step>,
}

/// A step.
#[derive(Debug, Deserialize)]
struct Step {
    /// Its words in the model.
    title: String,
    /// What it failed with, whose words are not kept.
    error: Option<IgnoredAny>,
}

/// What each scenario showed, by its name without `scenario:`.
#[derive(Debug, Default)]
pub(super) struct Shown {
    /// The runs of each.
    scenarios: BTreeMap<String, Runs>,
}

/// The runs of one scenario.
#[derive(Debug, Default)]
struct Runs {
    /// How often each test of its file ran, by the test's name.
    counts: BTreeMap<String, usize>,
    /// Whether one ended as anything but passed, or was asked for and did not run.
    is_broken: bool,
    /// What was done, as [`Runs::tell`] says it.
    steps: Vec<String>,
}

impl Runs {
    /// Adds `test`, which the file calls `title`.
    fn add(&mut self, title: &str, test: Test) {
        let count = self.counts.entry(title.to_owned()).or_default();
        // The runner tries one again only where its settings say so, and its last word
        // counts, as its exit does. Those before are told.
        match test.results.last() {
            Some(last) => {
                *count = count.saturating_add(1);
                self.is_broken |= last.status != PASSED;
            }
            None => self.is_broken = true,
        }
        for ran in test.results {
            self.tell(ran);
        }
    }

    /// Adds what `ran` did. A run that passed is its steps and a line that ends them, so
    /// that no two runs read as one; any other is one line, which is no step of a scenario.
    fn tell(&mut self, ran: Ran) {
        let steps = ran.steps.into_iter();
        let mut told: Vec<String> = if ran.status == PASSED {
            steps.map(|step| step.title).collect()
        } else {
            let steps: Vec<String> = steps
                .map(|step| match step.error {
                    Some(_) => format!("`{}`, which failed", step.title),
                    None => format!("`{}`", step.title),
                })
                .collect();
            self.steps.push(format!(
                "a run ended as `{}`, after {}",
                ran.status,
                match steps.as_slice() {
                    [] => "no step".to_owned(),
                    steps => steps.join(", "),
                }
            ));
            return;
        };
        told.push(ENDED.to_owned());
        // The same again shows no more.
        if !self.steps.windows(told.len()).any(|one| one == told) {
            self.steps.extend(told);
        }
    }

    /// Whether each test of the file ran `times` times, and passed.
    fn held(&self, times: usize) -> bool {
        !self.is_broken
            && !self.counts.is_empty()
            && self.counts.values().all(|count| *count == times)
    }
}

impl Report {
    /// A file for the report of a run in the app at `root`.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when its folder cannot be made or an older one cannot be deleted.
    pub(super) fn new(root: &Path) -> Result<Self, Error> {
        let file = git::scratch(root)?.join(format!("scenarios-{}.json", std::process::id()));
        if file.exists() {
            fs::remove_file(&file).map_err(Error::io("delete an older report"))?;
        }
        let path = file.to_string_lossy().into_owned();
        Ok(Self { file, path })
    }

    /// Its path.
    pub(super) fn path(&self) -> &str {
        &self.path
    }

    /// Adds what it says to `shown`, and deletes it.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when there is none or it is no report, and [`Error::Io`].
    pub(super) fn told(self, shown: &mut Shown) -> Result<(), Error> {
        let text = engine::read(&self.file)?
            .ok_or_else(|| Error::Refused("the scenarios' runner left no report".to_owned()))?;
        fs::remove_file(&self.file).map_err(Error::io("delete the scenarios' report"))?;
        let whole: Whole = serde_json::from_str(&text).map_err(|error| {
            Error::Refused(format!("the scenarios' report cannot be read: {error}"))
        })?;
        for File { file, suite } in whole.suites {
            let name = file.strip_suffix(SPEC).unwrap_or(&file);
            shown.add(name, suite);
        }
        Ok(())
    }
}

impl Shown {
    /// Adds the tests of `suite`, and of the groups in it, to the scenario `name`.
    fn add(&mut self, name: &str, suite: Suite) {
        for spec in suite.specs {
            let runs = self.scenarios.entry(name.to_owned()).or_default();
            // One with no run at all is there, and counts for none.
            runs.counts.entry(spec.title.clone()).or_default();
            for test in spec.tests {
                runs.add(&spec.title, test);
            }
        }
        for suite in suite.suites {
            self.add(name, suite);
        }
    }

    /// What `one`, which was to run `times` times, showed, with the digest of its spec in
    /// the app at `root`. One that no report has, or whose spec is gone, did not hold.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when its spec cannot be read.
    pub(super) fn of(&self, root: &Path, one: &Chosen<'_>, times: usize) -> Result<Tried, Error> {
        let source = engine::read(&root.join(one.file()))?;
        let runs = self
            .scenarios
            .get(&format!("{}/{}", one.capability, one.id));
        Ok(Tried {
            name: one.name(),
            held: source.is_some() && runs.is_some_and(|runs| runs.held(times)),
            source: source.map(|text| rustal_wf::digest(&text)),
            steps: runs.map(|runs| runs.steps.clone()).unwrap_or_default(),
        })
    }
}
