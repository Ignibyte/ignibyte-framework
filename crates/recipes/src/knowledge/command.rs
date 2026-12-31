//! `ignibyte wf read`: prints the app's own passages, a page at a time, and names a
//! page that came back.

use std::fs;
use std::path::Path;

use rustal_wf::Event;

use crate::error::Error;
use crate::knowledge::address::Address;
use crate::knowledge::log;
use crate::knowledge::log::Log;
use crate::knowledge::log::Printed;
use crate::knowledge::log::What;
use crate::knowledge::open::Open;
use crate::knowledge::page;
use crate::knowledge::scope::Gatherer;
use crate::knowledge::scope::Sources;

/// What `ignibyte wf read` was given.
#[derive(Debug)]
pub(crate) struct Asked<'given> {
    /// `--for`: what the change is asked to do.
    pub(crate) purpose: Option<&'given str>,
    /// `--page`, from 1.
    pub(crate) page: usize,
    /// Each `--took`.
    pub(crate) took: Vec<String>,
    /// The addresses.
    pub(crate) addresses: Vec<String>,
}

/// Runs `ignibyte wf read` in the app at `root`, and gives all that it prints.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open, for an address that is none, when what
/// stands at one is not known, and for a name no page has.
pub(crate) fn read(root: &Path, asked: &Asked<'_>) -> Result<String, Error> {
    if !asked.took.is_empty() {
        return took(root, asked);
    }
    let Some(mut open) = Open::of(root)? else {
        return Err(Error::Refused(
            "no run is open, and a reading is of one; `ignibyte wf start <name>` begins it"
                .to_owned(),
        ));
    };
    let mut addresses = Address::read(&asked.addresses).map_err(Error::Refused)?;
    if addresses.is_empty() {
        if asked.purpose.is_none() {
            return Err(Error::Refused(
                "name what to read, such as `entity:Locker/deposit`, or say what the change is \
                 with `--for`, which prints the names there are"
                    .to_owned(),
            ));
        }
        addresses.push(Address::Inventory);
    }
    let sources = Sources::of(root, open.run.base())?;
    let mut gatherer = Gatherer::new(&sources, /* decides_heads */ false)?;
    for address in &addresses {
        // What is not known is said of the address, whatever it leads to.
        sources.versions(address)?;
        gatherer.touch(address)?;
    }
    let scope = gatherer.scope();
    if scope.required.is_empty() {
        let names: Vec<String> = addresses.iter().map(ToString::to_string).collect();
        return Err(Error::Refused(format!(
            "{} has no section that says which files it explains, so nothing of it is a source",
            names.join(", ")
        )));
    }
    let pages = page::pages(root, &sources, &scope, asked.purpose)?;
    let of = pages.len();
    let nth = asked.page;
    let Some(own) = nth.checked_sub(1).and_then(|at| pages.get(at)) else {
        return Err(Error::Refused(format!(
            "there is no page {nth}: what was asked for is on {}",
            page::counted(of, "page")
        )));
    };

    let event = Event::Read {
        asked: addresses.iter().map(ToString::to_string).collect(),
        passages: page::passages(&pages),
    };
    if is_new(&open, &event) {
        open.add(root, event)?;
    }
    let (reading, token) = (log::random::<8>()?, log::random::<16>()?);
    let framed = page::framed(&own.text, nth, of, &reading, &token);
    let file = log::page(root, &reading)?;
    fs::write(&file, &own.text).map_err(Error::io(format!("write {}", file.display())))?;
    Log::open(root)?.add(What::Printed(Printed {
        run: open.id(),
        page: rustal_wf::digest(&own.text),
        frame: rustal_wf::digest(&framed),
        token: rustal_wf::digest(&token),
        passages: own.passages.clone(),
        reading,
    }))?;
    Ok(framed)
}

/// Whether `event` asks for something, or has a passage in a version, that no reading
/// of the run has yet.
fn is_new(open: &Open, event: &Event) -> bool {
    let Event::Read {
        asked: new,
        passages: now,
    } = event
    else {
        return false;
    };
    let had = |is: &dyn Fn(&[String], &[rustal_wf::Passage]) -> bool| {
        open.events().iter().any(|(_, event)| match event {
            Event::Read { asked, passages } => is(asked, passages),
            _ => false,
        })
    };
    !had(&|_, _| true)
        || new.iter().any(|one| !had(&|asked, _| asked.contains(one)))
        || now
            .iter()
            .any(|one| !had(&|_, passages| passages.contains(one)))
}

/// `--took`: says that the pages these names stand in came back. Whether they did is
/// told by the client's hooks, and never by this.
fn took(root: &Path, asked: &Asked<'_>) -> Result<String, Error> {
    if !asked.addresses.is_empty() || asked.purpose.is_some() {
        return Err(Error::Refused(
            "`--took` names pages that came back, and reads nothing; read in a call of its own"
                .to_owned(),
        ));
    }
    let log = Log::open(root)?;
    for name in &asked.took {
        let own = rustal_wf::digest(name);
        let is_known = log.entries.iter().any(|entry| match &entry.what {
            What::Printed(one) => one.token == own,
            What::After {
                delivery: Some(one),
                ..
            } => one.challenge == own,
            _ => false,
        });
        if !is_known {
            return Err(Error::Refused(
                "no page that was printed here has that name; read it again".to_owned(),
            ));
        }
    }
    Ok("noted".to_owned())
}
