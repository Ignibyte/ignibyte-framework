//! The fictional engine of `planted/complete/`, in a repository of its own.

use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs::File;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use crate::support;
use crate::support::Answer;

/// The engine, laid out in a scratch checkout.
#[derive(Debug)]
pub(crate) struct Fiction {
    /// The checkout the tool is run in. It ignores its folder `kept`, which is private.
    pub(crate) root: PathBuf,
    /// The Git folder of the engine's history.
    pub(crate) history: PathBuf,
    /// Its profile.
    pub(crate) profile: PathBuf,
    /// Its committed manifest.
    pub(crate) golden: PathBuf,
}

impl Fiction {
    /// The engine in the scratch folder `name`.
    pub(crate) fn new(name: &str) -> Result<Self, String> {
        let complete = Path::new(support::CRATE).join("planted/complete");
        let root = support::scratch(name)?;
        support::git(&root, &["init", "--quiet"])?;
        support::put(&root.join(".gitignore"), "/kept/\n/history.git/\n")?;
        support::made(&root.join("kept"))?;
        let history = root.join("history.git");
        support::git(&root, &["init", "--quiet", "--bare", "history.git"])?;
        read(&history, &complete.join("history.stream"))?;
        Ok(Self {
            root,
            history,
            profile: complete.join("profile.toml"),
            golden: complete.join("golden.json"),
        })
    }

    /// Adds the branch `name` after `first`, at the time `at`, with `text` as the case at
    /// `path`. Gives the id of its commit.
    pub(crate) fn add(
        &self,
        name: &str,
        at: u64,
        path: &str,
        text: &str,
    ) -> Result<String, String> {
        let (long, size) = (name.len(), text.len());
        let stream = self.root.join(format!("{name}.stream"));
        let told = format!(
            "commit refs/heads/{name}\ncommitter Nobody <nobody@example.test> {at} +0000\n\
             data {long}\n{name}\nfrom refs/heads/first^0\n\
             M 100644 inline {path}\ndata {size}\n{text}\n"
        );
        support::put(&stream, &told)?;
        read(&self.history, &stream)?;
        let commit = support::git(&self.history, &["rev-parse", name])?;
        Ok(commit.said.trim_end().to_owned())
    }

    /// Runs `freeze` by its profile with `more`, to `out`.
    pub(crate) fn freeze(&self, out: &Path, more: &[&OsStr]) -> Result<Answer, String> {
        let repo = self.repo();
        let mut arguments: Vec<&OsStr> = vec![
            "freeze".as_ref(),
            "--profile".as_ref(),
            self.profile.as_ref(),
            "--out".as_ref(),
            out.as_ref(),
            "--repo".as_ref(),
            repo.as_ref(),
        ];
        arguments.extend(more);
        support::parity(&self.root, &arguments)
    }

    /// Freezes `revision` beside its golden, to a file of that name.
    pub(crate) fn later(&self, revision: &str) -> Result<(PathBuf, Answer), String> {
        let out = self.root.join(format!("{revision}.json"));
        let at = format!("fiction={revision}");
        let more: [&OsStr; 4] = [
            "--at".as_ref(),
            at.as_ref(),
            "--parent".as_ref(),
            self.golden.as_ref(),
        ];
        let answer = self.freeze(&out, &more)?;
        Ok((out, answer))
    }

    /// Freezes the local files of `folder` beside its golden, to `out`.
    pub(crate) fn local(&self, folder: &str, out: &Path) -> Result<Answer, String> {
        let overlay = format!("fiction={folder}");
        let more: [&OsStr; 4] = [
            "--overlay".as_ref(),
            overlay.as_ref(),
            "--parent".as_ref(),
            self.golden.as_ref(),
        ];
        self.freeze(out, &more)
    }

    /// Compares `old` and `new`, made again from their sources first.
    pub(crate) fn compare(&self, old: &Path, new: &Path) -> Result<Answer, String> {
        let repo = self.repo();
        let arguments: [&OsStr; 7] = [
            "compare".as_ref(),
            old.as_ref(),
            new.as_ref(),
            "--profile".as_ref(),
            self.profile.as_ref(),
            "--repo".as_ref(),
            repo.as_ref(),
        ];
        support::parity(&self.root, &arguments)
    }

    /// Compares `old` and `new` by what they say alone.
    pub(crate) fn compare_alone(&self, old: &Path, new: &Path) -> Result<Answer, String> {
        let arguments: [&OsStr; 3] = ["compare".as_ref(), old.as_ref(), new.as_ref()];
        support::parity(&self.root, &arguments)
    }

    /// Where its repository is, as `--repo` takes it.
    fn repo(&self) -> OsString {
        let mut repo = OsString::from("fiction=");
        repo.push(&self.history);
        repo
    }
}

/// Reads the commits of `stream` into the Git folder `history`.
fn read(history: &Path, stream: &Path) -> Result<(), String> {
    let stream = File::open(stream).map_err(|error| support::fault(stream, &error))?;
    let mut import = Command::new("git");
    import
        .args(["fast-import", "--quiet"])
        .current_dir(history)
        .stdin(stream);
    support::answer(import)?.done()?;
    Ok(())
}
