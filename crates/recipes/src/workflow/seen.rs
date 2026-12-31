//! What a run's tests saw, `runs/<name>.seen.jsonl`: each round on the exact tree and
//! promise it ran on, one that failed too. A pass of test names the line it stands on.

use std::env;
use std::fs;
use std::path::Path;

use rustal_wf::Chain;
use rustal_wf::Log;
use rustal_wf::Observation;
use rustal_wf::Program;
use serde_json::Value;

use crate::engine;
use crate::error::Error;
use crate::rules;
use crate::surface;
use crate::workflow::store;

/// What the file's name ends in.
pub(crate) const SUFFIX: &str = ".seen.jsonl";

/// What a proof that names a round's line begins with.
pub(super) const SEEN: &str = "seen:";

/// The packages of the app that take part in its tests, by the names they are told by.
const PACKAGES: [(&str, &str); 2] = [("playwright", "@playwright/test"), ("axe", "axe-core")];

/// The path, in the app, of what the tests of the run `name` saw.
pub(crate) fn path(name: &str) -> String {
    format!("{}/{name}{SUFFIX}", store::RUNS)
}

/// What the tests of the run `name` saw; nothing when none were kept.
///
/// # Errors
///
/// [`Error::Refused`] when the file is not what was written, and [`Error::Io`].
pub(crate) fn load(root: &Path, name: &str) -> Result<Chain<Observation>, Error> {
    held(&store::text(root, &path(name))?, name)
}

/// What `text`, of the run `name`, tells.
fn held(text: &str, name: &str) -> Result<Chain<Observation>, Error> {
    let fault = |fault: &str| Error::Refused(format!("{}: {fault}", path(name)));
    let chain = Chain::<Observation>::read(text).map_err(|broken| fault(&broken.to_string()))?;
    for (_, one) in chain.events() {
        if one.run != name {
            return Err(fault(&format!("a round is of the run `{}`", one.run)));
        }
        if let Some(why) = one.fault() {
            return Err(fault(&format!("a round shows nothing: {why}")));
        }
    }
    Ok(chain)
}

/// Keeps `observation`, of the run as `log` has it, and answers the hash of its line.
///
/// # Errors
///
/// [`Error::Refused`] when it shows nothing or the run went on, what [`load`] returns,
/// and [`Error::Io`] when it cannot be written.
pub(super) fn add(root: &Path, log: &Log, observation: Observation) -> Result<String, Error> {
    if let Some(why) = observation.fault() {
        return Err(Error::Refused(format!("the tests show nothing: {why}")));
    }
    let name = observation.run.clone();
    let mut line = String::new();
    store::within(root, &name, log, |_| {
        store::grow(root, &path(&name), |text| {
            let mut chain = held(text, &name)?;
            let text = chain
                .add(&rules::moment(), observation)
                .map_err(|broken| Error::Refused(broken.to_string()))?;
            chain.last().unwrap_or_default().clone_into(&mut line);
            Ok(text)
        })
    })?;
    Ok(line)
}

/// The programs that take part in the tests of the app at `root`: this one, the app as it
/// was built, and the packages that drive its browser.
///
/// # Errors
///
/// [`Error::Io`] when this program cannot be read.
pub(super) fn programs(root: &Path) -> Result<Vec<Program>, Error> {
    let own = env::current_exe().map_err(Error::io("find the running `ignibyte`"))?;
    let own = fs::read(own).map_err(Error::io("read the running `ignibyte`"))?;
    let mut out = vec![Program {
        name: "ignibyte".to_owned(),
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        hash: Some(rustal_wf::digest_of(&own)),
    }];
    // One that was not built is told with no hash.
    let app = fs::read(root.join(surface::built(root)?)).ok();
    out.push(Program {
        name: "app".to_owned(),
        version: None,
        hash: app.map(|bytes| rustal_wf::digest_of(&bytes)),
    });
    for (name, package) in PACKAGES {
        let manifest = root.join(format!("node_modules/{package}/package.json"));
        let text = engine::read(&manifest)?.unwrap_or_default();
        let version = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|value| value.get("version")?.as_str().map(str::to_owned));
        out.push(Program {
            name: name.to_owned(),
            version,
            hash: None,
        });
    }
    Ok(out)
}
