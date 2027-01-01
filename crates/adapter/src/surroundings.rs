//! What a program is given of the caller's environment, and where cargo, node and npm are.

use std::env;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use serde_json::json;

use crate::fault::Fault;
use crate::fault::Word;
use crate::report::Effect;
use crate::report::Report;
use crate::run;

/// The caller's variables that are handed on, beside `PATH`. No other is: a database, a target
/// folder, a compiler's flag, one of git's or a key would be another project's.
pub const HANDED: [&str; 8] = [
    "HOME",
    "USER",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "PLAYWRIGHT_BROWSERS_PATH",
];

/// What every program is given: rustup fetches no toolchain on the way.
const ALWAYS: [(&str, &str); 1] = [("RUSTUP_AUTO_INSTALL", "0")];

/// What each is given beside it when no network is to be used. npm asks the registry whether there
/// is a newer npm even so, unless it is told not to.
const OFFLINE: [(&str, &str); 3] = [
    ("CARGO_NET_OFFLINE", "true"),
    ("npm_config_offline", "true"),
    ("npm_config_update_notifier", "false"),
];

/// What an app is made and built with.
const TOOLS: [&str; 5] = ["rustc", "cargo", "node", "npm", "git"];

/// Where cargo puts what it builds, and what it keeps meanwhile.
const TARGET: [&str; 2] = ["CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"];

/// The first program `name` in the folders `path`.
fn first(path: &[PathBuf], name: &str) -> Option<PathBuf> {
    let mut all = path.iter().map(|folder| folder.join(name));
    all.find(|path| {
        path.metadata()
            .is_ok_and(|its| its.is_file() && its.permissions().mode() & 0o111 != 0)
    })
}

/// The folders of `PATH` that are whole paths: another would be a folder of the project.
fn folders() -> Vec<PathBuf> {
    env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .filter(|folder| folder.is_absolute())
        .collect()
}

/// The program `name` that an operation would start, by `PATH` as it is now.
#[must_use]
pub fn find(name: &str) -> Option<PathBuf> {
    first(&folders(), name)
}

/// The environment of the programs of one request.
#[derive(Debug)]
pub(crate) struct Surroundings {
    /// The folders of `PATH` that are whole paths: another would be a folder of the project.
    path: Vec<PathBuf>,
    /// The variables, `PATH` among them.
    variables: Vec<(OsString, OsString)>,
}

impl Surroundings {
    /// What is handed on of the caller's for the project at `root`, with no network when it
    /// `is_offline`. cargo builds in the project's own `target/`, whatever a file of cargo's
    /// settings says.
    pub(crate) fn of(is_offline: bool, root: &Path) -> Self {
        let path = folders();
        let mut variables: Vec<(OsString, OsString)> = HANDED
            .iter()
            .filter_map(|name| Some(((*name).into(), env::var_os(name)?)))
            .collect();
        // A folder whose name holds the separator came of no `PATH`.
        variables.push(("PATH".into(), env::join_paths(&path).unwrap_or_default()));
        let set = ALWAYS.iter().chain(OFFLINE.iter().filter(|_| is_offline));
        variables.extend(set.map(|(name, value)| ((*name).into(), (*value).into())));
        let target = root.join("target");
        variables.extend(TARGET.map(|name| (name.into(), target.clone().into())));
        Self { path, variables }
    }

    /// Gives `command` this environment and no other.
    pub(crate) fn give(&self, command: &mut Command) {
        command
            .env_clear()
            .envs(self.variables.iter().map(|(name, value)| (name, value)));
    }

    /// The first program `name` in `PATH`.
    fn find(&self, name: &str) -> Option<PathBuf> {
        first(&self.path, name)
    }

    /// The program `name`, once it has answered with its version in `folder`.
    fn answers(
        &self,
        name: &str,
        folder: &Path,
        report: &mut Report,
        missing: impl Fn(String) -> Fault,
    ) -> Result<PathBuf, Fault> {
        let path = self
            .find(name)
            .ok_or_else(|| missing(format!("there is no `{name}` in PATH")))?;
        let mut command = Command::new(&path);
        command.arg("--version").current_dir(folder);
        self.give(&mut command);
        let ran = run::whole(report, name, None, command, Effect::None)?;
        if ran.is_good() {
            Ok(path)
        } else {
            Err(missing(format!(
                "`{} --version` did not answer in {}",
                path.display(),
                folder.display()
            )))
        }
    }

    /// Each tool the engine's apps are made and built with, asked its version in `folder`: where
    /// it is, and what it says, or why it does not answer. The first in `PATH` is the one meant.
    pub(crate) fn told(&self, folder: &Path, report: &mut Report) -> Value {
        let mut all = Vec::new();
        for name in TOOLS {
            let Some(path) = self.find(name) else {
                let fault = format!("there is no `{name}` in PATH");
                all.push(json!({ "name": name, "path": null, "version": null, "fault": fault }));
                continue;
            };
            let mut command = Command::new(&path);
            command.arg("--version").current_dir(folder);
            self.give(&mut command);
            let (version, fault) = match run::whole(report, name, None, command, Effect::None) {
                // One that ends well and says nothing is not known to be the tool.
                Ok(ran) if ran.is_good() && !ran.text.trim().is_empty() => {
                    let line = ran.text.trim().lines().next().unwrap_or_default();
                    (Some(line.trim().to_owned()), None)
                }
                Ok(_) => (None, Some("it did not answer with its version".to_owned())),
                Err(fault) => (None, Some(fault.says().to_owned())),
            };
            all.push(json!({ "name": name, "path": path, "version": version, "fault": fault }));
        }
        Value::Array(all)
    }

    /// cargo, with a rustc to run, of the toolchain that `folder` names.
    ///
    /// # Errors
    ///
    /// `compiler-missing`.
    pub(crate) fn compiler(&self, folder: &Path, report: &mut Report) -> Result<PathBuf, Fault> {
        let missing = |why| {
            Fault::new(
                Word::CompilerMissing,
                format!("{why}; install the toolchain the project names, for none is fetched here"),
            )
        };
        self.answers("rustc", folder, report, missing)?;
        self.answers("cargo", folder, report, missing)
    }

    /// npm, with a node to run it.
    ///
    /// # Errors
    ///
    /// `node-missing`.
    pub(crate) fn node(&self, folder: &Path, report: &mut Report) -> Result<PathBuf, Fault> {
        let missing = |why| Fault::new(Word::NodeMissing, format!("{why}; install node and npm"));
        self.answers("node", folder, report, missing)?;
        self.answers("npm", folder, report, missing)
    }
}
