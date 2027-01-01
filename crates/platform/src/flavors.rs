//! What a new project can be made by here and now.

use ignibyte_pair::here;
use serde_json::json;

use crate::engines::Engines;
use crate::fault::Fault;
use crate::home::Home;
use crate::qualified::SCOPE;
use crate::said::Told;

/// The packages by which a release says what it is built on.
const FRAMEWORK: [&str; 1] = ["laravel-rust"];

/// Every flavor that is installed whole and qualified as it is now. What is not is no part of it:
/// `doctor` says why.
///
/// # Errors
///
/// What reading the installation refuses.
pub fn flavors(home: &Home) -> Result<Told, Fault> {
    let engines = Engines::of(home)?;
    let at = here()?;
    let known = engines.known();
    let mut offers = Vec::new();
    let mut lines = Vec::new();
    for its in known.iter().map(|one| &one.provider) {
        let is_offered = engines.sound(&its.engine, &its.revision).is_ok()
            && engines.seen(&its.engine, &its.revision, &at, None).is_ok();
        if !is_offered {
            continue;
        }
        let packages = its.lock.packages.iter();
        let built: Vec<String> = packages
            .filter(|one| FRAMEWORK.contains(&one.name.as_str()))
            .map(|one| {
                format!(
                    "{} {}",
                    one.name,
                    one.version.as_deref().unwrap_or_default()
                )
            })
            .collect();
        let is_chosen = engines.choices.release_of(&its.engine) == Some(&its.revision);
        let mut line = format!(
            "{} {} on {}, for local development on this machine",
            its.engine,
            its.revision,
            built.join(", ")
        );
        if is_chosen {
            line.push_str("; `new` takes this one");
        }
        lines.push(line);
        offers.push(json!({
            "flavor": its.engine,
            "release": its.revision,
            "built_on": built,
            "scope": SCOPE,
            "is_chosen": is_chosen,
        }));
    }
    if lines.is_empty() {
        lines.push(
            "no application flavor can be chosen: none that is installed is qualified here as it \
             is now. `ignibyte doctor` says why, and `ignibyte qualify <new folder> --flavor rust \
             --starter <checkout>` sees whether one works"
                .to_owned(),
        );
    }
    Ok(Told {
        text: format!(
            "{:#}",
            json!({ "schema": "ignibyte.flavors/1", "flavors": offers })
        ),
        summary: lines.join("\n"),
        fault: None,
    })
}
