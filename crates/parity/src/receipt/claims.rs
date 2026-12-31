//! What each proof of the `proofs` lane claims, takes for given and leaves out.
//!
//! The claim is the harness's own doc, or the theorem's, and what it takes for given is read
//! from its body, so neither is written twice. `claims.toml` adds what cannot be read there:
//! what the proof says nothing of, and the named test that shows it, or that none does.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;

use super::Log;
use crate::error::Error;
use crate::receipt;

/// The file of what is added to the proofs' own docs. It is read beside them, from the same
/// checkout, for a program may be older than the tree it is asked about.
const ADDED: &str = "crates/parity/claims.toml";

/// The crates Kani proves, as `bin/proofs.sh` names them.
const CRATES: [&str; 2] = ["crates/workflow", "crates/proofs"];

/// The file that says what Lean proves, and the axioms of each.
const LAWS: &str = "lean/Laws.lean";

/// The name of Lean's claims in the log, where a crate's stands for Kani's.
const LEAN: &str = "lean";

/// What no proof here says anything of, whatever it claims.
const NEVER: &str = "HTTP, database and browser behavior is not established by it";

/// What a named test is, said with every list of claims.
pub const LINKS: &str = "a related test is a link: it is there, and neither the proof nor this list \
                         says that it ran or passed. A feature's gate runs the tests of its own \
                         cases alone, and names those cases";

/// What is added to one proof's doc.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Added {
    /// The proof, as the log names it.
    proof: String,
    /// What it says nothing of.
    leaves_out: String,
    /// The tests that show that, each a file, or a file and the test in it.
    shown_by: Vec<String>,
}

/// The file of them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    /// Each.
    claim: Vec<Added>,
}

/// A proof, and what it is worth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// Its name, as the log has it: `<crate> <proof>`.
    pub proof: String,
    /// Its file.
    pub file: String,
    /// What it claims, in its own words.
    pub says: String,
    /// What it takes for given: its bounds, its assumptions, or its axioms.
    pub assumes: Vec<String>,
    /// What it says nothing of.
    pub leaves_out: String,
    /// The tests that show that.
    pub shown_by: Vec<String>,
}

impl fmt::Display for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "claim: {} ({})", self.proof, self.file)?;
        writeln!(f, "  says: {}", self.says)?;
        for one in &self.assumes {
            writeln!(f, "  takes for given: {one}")?;
        }
        writeln!(f, "  leaves out: {}; {NEVER}", self.leaves_out)?;
        if self.shown_by.is_empty() {
            writeln!(f, "  related test: none is named")
        } else {
            writeln!(f, "  related test: {}", self.shown_by.join(", "))
        }
    }
}

/// Each claim of the checkout at `root`, by its name.
///
/// # Errors
///
/// [`Error::Refused`] when a proof has no row in its `claims.toml`, a row has no proof, or a
/// test that a row names is not there, and [`Error::Io`].
pub fn all(root: &Path) -> Result<Vec<Claim>, Error> {
    let file: File = toml::from_str(&read(&root.join(ADDED))?)
        .map_err(|error| Error::Refused(format!("{ADDED} cannot be read: {error}")))?;
    let mut added = BTreeMap::new();
    for one in file.claim {
        if let Some(twice) = added.insert(one.proof.clone(), one) {
            return receipt::refused(&format!("claims.toml has `{}` twice", twice.proof));
        }
    }
    let mut found = Vec::new();
    for folder in CRATES {
        let files = sources(&root.join(folder).join("src"))?;
        for file in files {
            let text = read(&file)?;
            found.extend(harnesses(folder, &shown(root, &file), &text));
        }
    }
    found.extend(theorems(root)?);
    for claim in &mut found {
        let Some(one) = added.remove(&claim.proof) else {
            return receipt::refused(&format!(
                "`{}` has no row in claims.toml, which says what it leaves out",
                claim.proof
            ));
        };
        for test in &one.shown_by {
            is_there(root, test)?;
        }
        claim.leaves_out = one.leaves_out;
        claim.shown_by = one.shown_by;
    }
    if let Some(proof) = added.keys().next() {
        return receipt::refused(&format!("claims.toml has `{proof}`, which is no proof"));
    }
    found.sort_by(|one, other| one.proof.cmp(&other.proof));
    Ok(found)
}

/// Holds `claims` to the log of the gate that proved them.
///
/// # Errors
///
/// [`Error::Refused`] naming a claim whose proof, or whose planted break, the log does not
/// tell, and a proof, or a planted break, the log tells that is of no claim here.
pub fn proved(claims: &[Claim], log: &Log) -> Result<(), Error> {
    for claim in claims {
        let name = &claim.proof;
        if !log.proved.contains(name) {
            return receipt::refused(&format!("the log does not say that `{name}` was proved"));
        }
        if !log.refused.contains(name) {
            return receipt::refused(&format!(
                "the log does not say that the planted break of `{name}` was refused"
            ));
        }
    }
    let is_claim = |name: &&String| claims.iter().any(|claim| claim.proof == **name);
    if let Some(name) = log.proved.iter().find(|name| !is_claim(name)) {
        return receipt::refused(&format!("the log proved `{name}`, which is no claim here"));
    }
    match log.refused.iter().find(|name| !is_claim(name)) {
        Some(name) => receipt::refused(&format!(
            "the log refused a planted break of `{name}`, which is no claim here"
        )),
        None => Ok(()),
    }
}

/// The claims of the Kani harnesses in `text`, the file `file` of the crate `folder`.
fn harnesses(folder: &str, file: &str, text: &str) -> Vec<Claim> {
    let mut found = Vec::new();
    let mut doc: Vec<&str> = Vec::new();
    let mut assumes = Vec::new();
    let mut is_proof = false;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if let Some(words) = line.strip_prefix("///") {
            doc.push(words.trim());
        } else if line == "#[kani::proof]" {
            is_proof = true;
        } else if let Some(bound) = line.strip_prefix("#[kani::") {
            assumes.push(bound.trim_end_matches(']').to_owned());
        } else if let Some(name) = line.strip_prefix("fn ").filter(|_| is_proof) {
            let name = name.split_once('(').map_or(name, |(name, _)| name);
            let body: Vec<&str> = lines.by_ref().take_while(|line| *line != "}").collect();
            assumes.extend(assumed(&body.join("\n")));
            found.push(Claim {
                proof: format!("{folder} {name}"),
                file: file.to_owned(),
                says: sentence(&doc),
                assumes: std::mem::take(&mut assumes),
                leaves_out: String::new(),
                shown_by: Vec::new(),
            });
            is_proof = false;
            doc.clear();
        } else if !line.starts_with("#[") {
            doc.clear();
            assumes.clear();
            is_proof = false;
        }
    }
    found
}

/// What the harness `body` assumes, each as it is written there.
fn assumed(body: &str) -> Vec<String> {
    let rest = body.split("kani::assume(").skip(1);
    rest.filter_map(|text| text.split_once(");"))
        .map(|(one, _)| {
            let words: Vec<&str> = one.split_whitespace().collect();
            words.join(" ")
        })
        .collect()
}

/// The claims that `lean/Laws.lean` names, each with its theorem's doc and its axioms.
fn theorems(root: &Path) -> Result<Vec<Claim>, Error> {
    let laws = read(&root.join(LAWS))?;
    let mut texts = Vec::new();
    let files = sources(&root.join("lean/Laws"))?;
    for file in files {
        texts.push((shown(root, &file), read(&file)?));
    }
    let mut found = Vec::new();
    let mut axioms = "";
    for line in laws.lines() {
        if let Some((_, told)) = line.split_once("depends on axioms: ") {
            axioms = told.trim_end_matches(" -/");
        }
        let Some(name) = line.strip_prefix("#guard_msgs in #print axioms Laws.") else {
            continue;
        };
        let starts = format!("\ntheorem {name} ");
        let placed = texts.iter().find_map(|(file, text)| {
            let (before, _) = text.split_once(&starts)?;
            let (_, doc) = before.rsplit_once("/-- ")?;
            Some((file, doc.trim_end().trim_end_matches("-/")))
        });
        let Some((file, doc)) = placed else {
            return receipt::refused(&format!("no theorem `{name}` with a doc is in lean/Laws"));
        };
        let lines: Vec<&str> = doc.lines().map(str::trim).collect();
        found.push(Claim {
            proof: format!("{LEAN} {name}"),
            file: file.clone(),
            says: sentence(&lines).replace("**", ""),
            assumes: vec![
                format!("Lean's axioms {axioms}"),
                "the model in lean/Laws, which is not the Rust itself".to_owned(),
            ],
            leaves_out: String::new(),
            shown_by: Vec::new(),
        });
    }
    Ok(found)
}

/// Whether `test`, a file or `<file>::<name>`, is in the checkout at `root`.
fn is_there(root: &Path, test: &str) -> Result<(), Error> {
    let (file, name) = test
        .split_once("::")
        .map_or((test, None), |(file, name)| (file, Some(name)));
    let source = read(&root.join(file))?;
    match name {
        Some(name) if !source.contains(&format!("fn {name}(")) => receipt::refused(&format!(
            "{file} has no test `{name}`, which claims.toml names"
        )),
        _ => Ok(()),
    }
}

/// The lines of a doc as one text.
fn sentence(lines: &[&str]) -> String {
    let words: Vec<&str> = lines
        .iter()
        .flat_map(|line| line.split_whitespace())
        .collect();
    words.join(" ")
}

/// Every `.rs` and `.lean` file under `folder`, in order.
fn sources(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut found = Vec::new();
    let mut left = vec![folder.to_path_buf()];
    while let Some(folder) = left.pop() {
        let entries = fs::read_dir(&folder).map_err(Error::io("read", &folder))?;
        for entry in entries {
            let path = entry.map_err(Error::io("read", &folder))?.path();
            if path.is_dir() {
                left.push(path);
            } else if path
                .extension()
                .is_some_and(|kind| kind == "rs" || kind == "lean")
            {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// `path` as the checkout at `root` names it.
fn shown(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    path.display().to_string()
}

/// The text of `path`.
fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(Error::io("read", path))
}
