//! What a person chooses, and what a shell is told.

use std::ffi::OsStr;
use std::ffi::OsString;

use ignibyte_pair::here;

use crate::choices::Browser;
use crate::engines::Engines;
use crate::fault::Fault;
use crate::fault::Word;
use crate::fault::usage;
use crate::home::BIN;
use crate::home::Home;
use crate::paths;
use crate::setup;

/// The program that opens the system's browser.
const OPENER: &str = if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

/// What is chosen anew.
#[derive(Debug, Default)]
pub struct Choice {
    /// The browser.
    pub browser: Option<Browser>,
    /// An engine, and the release that makes its new projects from now on.
    pub release: Option<(String, String)>,
}

/// Keeps `choice`, and says what is chosen. Nothing is opened.
///
/// # Errors
///
/// `browser-missing` for the system's browser with nothing to open it; `provider-missing` and
/// what else is wrong with a release that could make no project, `adapter-missing` and
/// `unqualified` too; and
/// `busy` and `changed`. The file of choices is then as it was.
pub fn configure(home: &Home, choice: &Choice) -> Result<String, Fault> {
    if choice.browser == Some(Browser::System) && setup::found(OsStr::new(OPENER)).is_none() {
        return Err(Fault::new(
            Word::BrowserMissing,
            format!("there is no `{OPENER}` in PATH to open a browser; choose `agent` or `manual`"),
        ));
    }
    if choice.browser.is_some() || choice.release.is_some() {
        let _held = home.hold()?;
        if let Some((engine, release)) = &choice.release {
            let engines = Engines::of(home)?;
            engines.adapter(engine, release)?;
            engines.qualified(engine, release, &here()?, None)?;
        }
        home.change(|choices| {
            if let Some((engine, release)) = &choice.release {
                choices.choose(engine, release);
            }
            choices.browser = choice.browser.or(choices.browser);
        })?;
    }
    let choices = home.choices()?;
    let mut lines = vec![match choices.browser {
        Some(browser) => format!("browser: {}", browser.as_str()),
        None => format!("browser: {}, until one is chosen", Browser::Agent.as_str()),
    }];
    let chosen = choices.chosen.iter();
    lines.extend(chosen.map(|one| {
        if choices.may_make(&one.engine, &one.release) {
            format!(
                "{} is chosen for new `{}` projects, and makes one only while it is qualified here",
                one.release, one.engine
            )
        } else {
            format!(
                "new `{}` projects cannot be made: {} has no adapter",
                one.engine, one.release
            )
        }
    }));
    Ok(lines.join("\n"))
}

/// The lines that make a shell, and a client started in it, ask this installation: they are for
/// `eval`, whatever characters its path has.
///
/// # Errors
///
/// `usage` for a folder with a `:`, which `PATH` cannot have.
pub fn shell(home: &Home) -> Result<OsString, Fault> {
    let bin = home.path().join(BIN);
    if paths::text(&bin)?.contains(':') {
        return Err(usage(format!(
            "{} has a `:`, which no folder in PATH can have",
            bin.display()
        )));
    }
    let mut lines = OsString::new();
    for (name, path) in [
        ("IGNIBYTE_PAIR", home.command()),
        ("IGNIBYTE_RELEASES", home.releases()),
    ] {
        lines.push(format!("export {name}="));
        lines.push(paths::quoted(&path));
        lines.push("\n");
    }
    lines.push("export PATH=");
    lines.push(paths::quoted(&bin));
    lines.push("\"${PATH:+:$PATH}\"\n");
    Ok(lines)
}
