//! What a gate of this repository is enough for, and what it is not.
//!
//! A gate leaves two things: its log, and the receipt that the log's last lines name. A
//! [`Receipt`] is read from both, of one gate, whole. It says which tree the lanes ran on,
//! with which programs, and how wide the gate was; and [`claims`] says what each proof of
//! the `proofs` lane claims, what it takes for given, and what it says nothing of.
//!
//! It runs no lane and gives no pass: `bin/delivery.py` judges a commit and a push.

pub mod claims;
mod header;
mod log;
mod sealed;

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;
use std::process::Command;

use crate::digest;
use crate::error::Error;

pub use self::header::Header;
pub use self::log::Lane;
pub use self::log::Log;
pub use self::log::Seal;
pub use self::log::Tool;
pub use self::sealed::Sealed;

/// The lanes that every gate which writes a receipt runs, in their order.
pub const FIRST: [&str; 17] = [
    "shell",
    "guard",
    "secrets",
    "typos",
    "fmt",
    "clippy",
    "doc",
    "pins",
    "deny",
    "proofs",
    "drift",
    "detectors",
    "surface",
    "trace",
    "tsc",
    "lint",
    "likeness",
];

/// The programs a log tells, as `bin/tools.sh` names them.
pub const TOOLS: [&str; 20] = [
    "rustc",
    "cargo",
    "clippy-driver",
    "rustfmt",
    "rustdoc",
    "cargo-deny",
    "kani-driver",
    "cbmc",
    "lean",
    "shellcheck",
    "typos",
    "node",
    "git",
    "python3",
    "gitleaks",
    "chromium-headless-shell",
    "postgres",
    "ignibyte",
    "ignibyte-gates",
    "trial",
];

/// What the seal is over, and what stands beside it.
const BOUND: &str = "sealed: the scope, the tree, the commit and the receipt. The times, the \
                     programs and the proofs are the log's own words: nothing seals them, so a \
                     line put there in its place and form would read the same";

/// What a gate, or what is asked of one, reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Every lane.
    Full,
    /// The first of them, and the cases one delivery's change affects.
    Feature,
}

impl Scope {
    /// The scope `word` names.
    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        match word {
            "full" => Some(Self::Full),
            "feature" => Some(Self::Feature),
            _ => None,
        }
    }

    /// The lanes of such a gate, in their order.
    #[must_use]
    pub fn lanes(self) -> Vec<&'static str> {
        let rest: &[&str] = match self {
            Self::Full => &["app", "scenarios", "browser", "receipt"],
            Self::Feature => &["affected", "receipt"],
        };
        [&FIRST, rest].concat()
    }

    /// What it is enough for, in words.
    fn reach(self) -> &'static str {
        match self {
            Self::Full => "every lane: enough for any delivery, a milestone too",
            Self::Feature => {
                "the lanes every gate runs, and the cases named below: enough for the one \
                 delivery it names, and for no milestone and no release"
            }
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Full => "full",
            Self::Feature => "feature",
        })
    }
}

/// How a receipt's tree stands to the one that is here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// They are the same.
    Current,
    /// This one is here now.
    Stale(String),
    /// The log does not say which tree it was of.
    Unrecorded,
}

/// One gate, read whole.
#[derive(Debug)]
pub struct Receipt {
    /// Its log.
    pub log: Log,
    /// What the receipt itself says, when it was given.
    pub sealed: Option<Sealed>,
}

impl Receipt {
    /// The gate whose log is `log`, with its receipt when there is one.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when a lane is missing, red, twice there or out of its order; when
    /// the lines are of two gates; when a feature's does not begin with its header, or another
    /// does; when the receipt is not the one the log names, or does not
    /// say what the log says; and when a feature's has no named check.
    pub fn read(log: &str, sealed: Option<&str>) -> Result<Self, Error> {
        let log = Log::read(log)?;
        let Some(text) = sealed else {
            return Ok(Self { log, sealed: None });
        };
        let Some(seal) = &log.seal else {
            return refused("the log names no receipt, so this one is not shown to be its own");
        };
        let is = digest::of(text.as_bytes());
        if is != seal.receipt {
            return refused(&format!(
                "the log names the receipt {}, and this one is {is}",
                seal.receipt
            ));
        }
        let sealed = Sealed::read(text)?;
        let same = [
            ("scope", sealed.scope == seal.scope),
            ("fingerprint", sealed.fingerprint == seal.fingerprint),
            ("head", sealed.head == seal.head),
        ];
        if let Some((what, _)) = same.iter().find(|(_, is_same)| !is_same) {
            return refused(&format!("the log and the receipt say another {what}"));
        }
        // `log` was read, so a feature's has its header, and a full one has none.
        if let Some(header) = &log.header {
            let same = [
                ("tickets", sealed.tickets.as_ref() == Some(&header.tickets)),
                ("section", sealed.section.as_ref() == Some(&header.section)),
                ("affected cases", sealed.cases == header.cases()?),
            ];
            if let Some((what, _)) = same.iter().find(|(_, is_same)| !is_same) {
                return refused(&format!(
                    "the log's header and the receipt do not say the same {what}"
                ));
            }
        }
        Ok(Self {
            log,
            sealed: Some(sealed),
        })
    }

    /// Whether the gate was wide enough for `wanted`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when it was not, or the log does not say how wide it was.
    pub fn is_for(&self, wanted: Scope) -> Result<(), Error> {
        let scope = self.log.seal.as_ref().map(|seal| seal.scope);
        match (scope, wanted) {
            (None, _) => refused("the log does not say its scope, so it is enough for nothing"),
            (Some(Scope::Feature), Scope::Full) => refused(
                "this is a feature's gate, which is not enough for a milestone: run \
                 `bin/gate.sh --diff`",
            ),
            _ => Ok(()),
        }
    }

    /// Whether the program `name` of the log has the bytes `bytes`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] when they are others, or the log does not name the program.
    pub fn is_tool(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let told = self.log.tools.iter().find(|tool| tool.name == name);
        let Some(hash) = told.and_then(|tool| tool.hash.as_deref()) else {
            return refused(&format!("the log does not say which `{name}` ran"));
        };
        let is = digest::of(bytes);
        if is == hash {
            Ok(())
        } else {
            refused(&format!(
                "the lanes ran the `{name}` that is {hash}, and this one is {is}"
            ))
        }
    }

    /// How its tree stands to the one with the fingerprint `now`.
    #[must_use]
    pub fn standing(&self, now: &str) -> Standing {
        match &self.log.seal {
            None => Standing::Unrecorded,
            Some(seal) if seal.fingerprint == now => Standing::Current,
            Some(_) => Standing::Stale(now.to_owned()),
        }
    }

    /// What nobody can know from it, a line for each.
    #[must_use]
    pub fn open(&self) -> Vec<String> {
        let mut open = Vec::new();
        if self.log.seal.is_none() {
            open.push("scope, tree and commit: unrecorded".to_owned());
        } else if self.sealed.is_none() {
            open.push("the receipt itself was not given".to_owned());
        }
        let told: BTreeSet<&str> = self
            .log
            .tools
            .iter()
            .filter(|tool| tool.hash.is_some())
            .map(|tool| tool.name.as_str())
            .collect();
        let untold: Vec<&str> = TOOLS
            .into_iter()
            .filter(|name| !told.contains(name))
            .collect();
        if !untold.is_empty() {
            open.push(format!("programs unrecorded: {}", untold.join(", ")));
        }
        let mute: Vec<&str> = self
            .log
            .tools
            .iter()
            .filter(|tool| tool.hash.is_some() && tool.version == log::UNRECORDED)
            .map(|tool| tool.name.as_str())
            .collect();
        if !mute.is_empty() {
            open.push(format!("versions unrecorded: {}", mute.join(", ")));
        }
        open
    }
}

impl fmt::Display for Receipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(seal) = &self.log.seal {
            writeln!(f, "scope: {}, {}", seal.scope, seal.scope.reach())?;
            writeln!(f, "tree: {}, on the commit {}", seal.fingerprint, seal.head)?;
            writeln!(f, "receipt: {}", seal.receipt)?;
        } else {
            writeln!(f, "scope: unrecorded")?;
        }
        if let Some(sealed) = &self.sealed {
            write!(f, "{sealed}")?;
        }
        writeln!(f, "lanes: {} passed", self.log.lanes.len())?;
        for lane in &self.log.lanes {
            writeln!(f, "  {lane}")?;
        }
        for tool in &self.log.tools {
            writeln!(f, "tool: {tool}")?;
        }
        if self.log.seal.is_some() {
            writeln!(f, "{BOUND}")?;
        }
        Ok(())
    }
}

/// The fingerprint of the checkout at `root`, as its own `bin/fingerprint.sh` has it.
///
/// # Errors
///
/// [`Error::Refused`] when that says none.
pub fn fingerprint(root: &Path) -> Result<String, Error> {
    let output = Command::new("/bin/bash")
        .arg("bin/fingerprint.sh")
        .current_dir(root)
        .output()
        .map_err(Error::io("run", root.join("bin/fingerprint.sh")))?;
    let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success() && digest::is_one(&said) {
        Ok(said)
    } else {
        refused("bin/fingerprint.sh says no fingerprint")
    }
}

/// A refusal of a receipt, for `why`.
fn refused<T>(why: &str) -> Result<T, Error> {
    Err(Error::Refused(why.to_owned()))
}
