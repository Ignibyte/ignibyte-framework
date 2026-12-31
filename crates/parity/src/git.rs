//! What Git's objects say. Nothing here writes, checks out, or asks a remote.

use std::collections::BTreeMap;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::process::ChildStdout;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::thread;

use crate::error::Error;
use crate::error::Kept;

/// What every call has: it takes no lock, sees no object put in another's place, and
/// brings nothing from a remote.
const ALWAYS: [&str; 3] = [
    "--no-optional-locks",
    "--no-replace-objects",
    "--no-lazy-fetch",
];

/// The variables that would send a call to another repository than the one named.
const ELSEWHERE: [&str; 7] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];

/// The mode Git gives another repository's commit.
const LINK: &str = "160000";

/// Where each repository of a profile is on this machine.
#[derive(Debug)]
pub struct Places {
    /// The checkout the command is run for.
    pub root: PathBuf,
    /// The Git folder of each repository `--repo` names.
    pub folders: BTreeMap<String, PathBuf>,
}

/// A repository, to be read.
#[derive(Debug)]
pub(crate) struct Repository<'place> {
    /// Its name in the profile.
    name: &'place str,
    /// The folder a call is made in.
    root: &'place Path,
    /// Its Git folder, or none for the one of `root`.
    folder: Option<&'place Path>,
}

/// One line of a commit's tree.
#[derive(Debug)]
pub(crate) struct Listed {
    /// Its mode.
    pub(crate) mode: String,
    /// Its object.
    pub(crate) object: String,
    /// Its path.
    pub(crate) path: String,
}

impl Listed {
    /// Whether it is another repository's commit, and no file.
    pub(crate) fn is_link(&self) -> bool {
        self.mode == LINK
    }
}

impl Places {
    /// The top of the checkout `folder` is in.
    ///
    /// # Errors
    ///
    /// [`Error::Git`] when it is in none.
    pub fn root(folder: &Path) -> Result<PathBuf, Error> {
        top(folder).ok_or_else(|| Error::Git {
            repository: folder.display().to_string(),
            said: "is in no checkout".to_owned(),
        })
    }

    /// The repository `name`, which is this checkout's own when `is_here` and no folder
    /// is given.
    pub(crate) fn repository<'place>(
        &'place self,
        name: &'place str,
        is_here: bool,
    ) -> Result<Repository<'place>, Error> {
        let folder = self.folders.get(name).map(PathBuf::as_path);
        if folder.is_none() && !is_here {
            return Err(Error::Profile(format!(
                "`{name}` is a repository of its own: say where it is with --repo {name}=<git folder>"
            )));
        }
        Ok(Repository {
            name,
            root: &self.root,
            folder,
        })
    }
}

impl Repository<'_> {
    /// The whole id of the commit `given` names.
    pub(crate) fn commit(&self, given: &str) -> Result<String, Error> {
        let wanted = format!("{given}^{{commit}}");
        let output = self.run(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &wanted,
        ])?;
        if output.status.success() {
            Ok(said(&output.stdout))
        } else {
            Err(self.missing(format!("commit {given}")))
        }
    }

    /// The tree of `commit`.
    pub(crate) fn tree(&self, commit: &str) -> Result<String, Error> {
        let wanted = format!("{commit}^{{tree}}");
        let output = self.run(&["rev-parse", "--verify", "--quiet", &wanted])?;
        if output.status.success() {
            Ok(said(&output.stdout))
        } else {
            Err(self.missing(format!("the tree of commit {commit}")))
        }
    }

    /// Every line of `commit`'s tree.
    pub(crate) fn listed(&self, commit: &str) -> Result<Vec<Listed>, Error> {
        let output = self.run(&["ls-tree", "-r", "-z", "--full-tree", commit])?;
        if !output.status.success() {
            return Err(self.missing(format!("a tree of commit {commit}")));
        }
        let text = String::from_utf8(output.stdout)
            .map_err(|error| self.fault(format!("a path is not UTF-8: {error}")))?;
        text.split_terminator('\0')
            .map(|line| listed(line).ok_or_else(|| self.fault(format!("cannot read `{line}`"))))
            .collect()
    }

    /// The bytes of each of `objects`, in their order.
    pub(crate) fn blobs(&self, objects: &[&str]) -> Result<Vec<Vec<u8>>, Error> {
        let mut child = self
            .command(&["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| self.fault(format!("cannot be run: {error}")))?;
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(self.fault("has no pipe".to_owned()));
        };
        let asked: String = objects.iter().map(|object| format!("{object}\n")).collect();
        // Asked beside the reading: Git answers while it is still being asked, and one
        // full pipe would stop the other.
        let read = thread::scope(|scope| {
            // Git that ends early takes no more questions; the reading says why.
            scope.spawn(move || input.write_all(asked.as_bytes()).is_ok());
            let mut output = BufReader::new(output);
            objects
                .iter()
                .map(|object| self.blob(&mut output, object))
                .collect::<Result<Vec<_>, Error>>()
        });
        let ended = child
            .wait()
            .map_err(|error| self.fault(format!("did not end: {error}")))?;
        let read = read?;
        if ended.success() {
            Ok(read)
        } else {
            Err(self.fault("cat-file ended with an error".to_owned()))
        }
    }

    /// Writes `paths` of `commit` as a tar file at `out`.
    pub(crate) fn archive(&self, commit: &str, paths: &[&str], out: &Path) -> Result<(), Error> {
        let out = format!("--output={}", out.display());
        let mut arguments = vec!["archive", "--format=tar", out.as_str(), commit, "--"];
        arguments.extend(paths);
        if self.run(&arguments)?.status.success() {
            Ok(())
        } else {
            Err(self.missing(format!("a file of commit {commit}")))
        }
    }

    /// The name Git gives an object of `bytes`. Nothing is written.
    pub(crate) fn object(&self, bytes: &[u8]) -> Result<String, Error> {
        let mut child = self
            .command(&["hash-object", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| self.fault(format!("cannot be run: {error}")))?;
        // Git answers once it has read them all. Dropped here, so that its input ends.
        let is_given = child
            .stdin
            .take()
            .is_some_and(|mut input| input.write_all(bytes).is_ok());
        let output = child
            .wait_with_output()
            .map_err(|error| self.fault(format!("did not end: {error}")))?;
        if is_given && output.status.success() {
            Ok(said(&output.stdout))
        } else {
            Err(self.fault("hash-object ended with an error".to_owned()))
        }
    }

    /// The next answer of `cat-file --batch`, which must be `object`'s.
    fn blob(&self, output: &mut BufReader<ChildStdout>, object: &str) -> Result<Vec<u8>, Error> {
        let mut head = String::new();
        output
            .read_line(&mut head)
            .map_err(|error| self.fault(format!("cannot be read: {error}")))?;
        let words: Vec<&str> = head.split_whitespace().collect();
        let [id, "blob", size] = words.as_slice() else {
            return Err(self.missing(format!("object {object}")));
        };
        let size: u64 = size
            .parse()
            .map_err(|error| self.fault(format!("a size cannot be read: {error}")))?;
        let mut bytes = Vec::new();
        output
            .by_ref()
            .take(size)
            .read_to_end(&mut bytes)
            .and_then(|_| output.read_exact(&mut [0]))
            .map_err(|error| self.fault(format!("{object} is cut short: {error}")))?;
        if *id == object {
            Ok(bytes)
        } else {
            Err(self.fault(format!("answered {id} for {object}")))
        }
    }

    /// The call of `arguments`, ready to run.
    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = call(self.root);
        if let Some(folder) = self.folder {
            command.arg("--git-dir").arg(folder);
        }
        command.args(arguments);
        command
    }

    /// What the call of `arguments` answers.
    fn run(&self, arguments: &[&str]) -> Result<Output, Error> {
        self.command(arguments)
            .output()
            .map_err(|error| self.fault(format!("cannot be run: {error}")))
    }

    /// The error of an object that is not here, with why it may not be.
    fn missing(&self, object: String) -> Error {
        Error::History {
            repository: self.name.to_owned(),
            object,
            clone: self.kept(),
        }
    }

    /// What kind of clone it is.
    fn kept(&self) -> Kept {
        let shallow = self.run(&["rev-parse", "--is-shallow-repository"]);
        if shallow.is_ok_and(|output| said(&output.stdout) == "true") {
            return Kept::Shallow;
        }
        // `remote -v` ends the line of a remote that leaves objects out with `[<filter>]`.
        let remotes = self.run(&["remote", "-v"]);
        if remotes.is_ok_and(|output| output.stdout.contains(&b'[')) {
            Kept::Partial
        } else {
            Kept::Whole
        }
    }

    /// Git's own fault in this repository.
    fn fault(&self, said: String) -> Error {
        Error::Git {
            repository: self.name.to_owned(),
            said,
        }
    }
}

/// The top of the checkout `folder` is in, or none when it is in none.
pub(crate) fn top(folder: &Path) -> Option<PathBuf> {
    answer(folder, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
}

/// Whether the repository of `folder` has a remote. One that cannot be asked has.
pub(crate) fn has_remote(folder: &Path) -> bool {
    answer(folder, &["remote"]).is_none_or(|names| !names.is_empty())
}

/// Whether the checkout at `root` ignores `path`.
pub(crate) fn ignores(root: &Path, path: &Path) -> bool {
    call(root)
        .args(["check-ignore", "--quiet", "--"])
        .arg(path)
        .output()
        .is_ok_and(|output| output.status.success())
}

/// What Git answers in `folder`, or none when it is an error.
fn answer(folder: &Path, arguments: &[&str]) -> Option<String> {
    let output = call(folder).args(arguments).output().ok()?;
    output.status.success().then(|| said(&output.stdout))
}

/// A call of Git in `folder`, with what every call has.
fn call(folder: &Path) -> Command {
    let mut command = Command::new("git");
    for name in ELSEWHERE {
        command.env_remove(name);
    }
    command.current_dir(folder).args(ALWAYS);
    command
}

/// One line of `ls-tree -z`: mode, kind and object, then a tab and the path.
fn listed(line: &str) -> Option<Listed> {
    let (head, path) = line.split_once('\t')?;
    let words: Vec<&str> = head.split(' ').collect();
    let [mode, _, object] = words.as_slice() else {
        return None;
    };
    Some(Listed {
        mode: (*mode).to_owned(),
        object: (*object).to_owned(),
        path: path.to_owned(),
    })
}

/// The one line Git printed.
fn said(output: &[u8]) -> String {
    String::from_utf8_lossy(output).trim_end().to_owned()
}
