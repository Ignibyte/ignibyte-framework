//! The engines of an installation, each release proven, and the project a folder is of.

use std::path::Path;
use std::path::PathBuf;

use ignibyte_adapter::ENGINE;
use ignibyte_pair::Prefix;
use ignibyte_pair::Release;
use ignibyte_pair::files;
use ignibyte_project::Asked;
use ignibyte_project::Known;
use ignibyte_project::Place;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::host;
use ignibyte_project::read;
use ignibyte_project::recorded;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;
use ignibyte_project::within;

use crate::choices::Choices;
use crate::choices::Other;
use crate::fault::Fault;
use crate::fault::Word;
use crate::home::Home;

/// The folder of other engines' releases.
pub(crate) const FOLDER: &str = "engines";

/// The document of a release there, its adapter, and the folder of its own files.
pub(crate) const DOCUMENT: &str = "provider.json";
pub(crate) const ADAPTER: &str = "adapter";
pub(crate) const FILES: &str = "files";

/// The most bytes of a release's lock.
pub(crate) const LOCK: u64 = 16 * 1024 * 1024;

/// A release of an engine that is not the command's own. Its document and its lock are the ones
/// that were installed.
#[derive(Debug)]
pub(crate) struct Foreign {
    /// What it is.
    pub(crate) known: Known,
    /// What the installation says of it.
    pub(crate) its: Other,
    /// Its folder.
    pub(crate) folder: PathBuf,
}

/// The program that answers for an engine, held to its bytes, and what it is given.
#[derive(Debug)]
pub(crate) struct Adapter {
    /// Where it is.
    pub(crate) program: PathBuf,
    /// The words before the folder of the releases, which is the last.
    pub(crate) words: Vec<&'static str>,
    /// The folder it finds its releases in.
    pub(crate) prefix: PathBuf,
    /// Whether it is this command itself.
    pub(crate) is_own: bool,
}

/// Every engine of an installation.
#[derive(Debug)]
pub(crate) struct Engines {
    /// The installation.
    pub(crate) home: Home,
    /// What was chosen in it.
    pub(crate) choices: Choices,
    /// The Rust engine's releases.
    pub(crate) own: Vec<Release>,
    /// Those of other engines.
    pub(crate) others: Vec<Foreign>,
    /// What is in a release's place and not trusted, with why.
    pub(crate) unsound: Vec<(PathBuf, Refusal)>,
}

/// Where the release `its` is in `home`, from its folder.
pub(crate) fn below(its: &Other) -> String {
    format!("{FOLDER}/{}/{}", its.engine, its.release)
}

/// Reads the release `its`, and holds its document and its lock to what was installed.
fn foreign(home: &Home, its: &Other) -> Result<Foreign, Refusal> {
    let below = below(its);
    let folder = home.path().join(&below);
    let document = format!("{below}/{DOCUMENT}");
    let path = home.path().join(&document);
    let differs = |what: &str| {
        Refusal::new(
            Its::ProviderDiffers,
            format!("{what} is not the one that was installed; restore it"),
        )
    };
    // Refuses a link on the way.
    within(home.path(), &document, LOCK)?;
    let known = Known::open(&path)?;
    if known.sha256 != its.document {
        return Err(differs(&path.display().to_string()));
    }
    if known.provider.engine != its.engine || known.provider.revision != its.release {
        return Err(differs(&folder.display().to_string()));
    }
    // Its adapter is handed this folder, so it is one, and no way to another.
    if !files::is_folder(&folder.join(FILES))? {
        return Err(differs(&folder.join(FILES).display().to_string()));
    }
    if let Some(due) = &known.provider.lock.sha256 {
        let lock = format!("{below}/{FILES}/{}", known.provider.lock.path);
        let is = within(home.path(), &lock, LOCK)?.map(|bytes| sha256(&bytes));
        if is.as_ref() != Some(due) {
            return Err(differs(&home.path().join(lock).display().to_string()));
        }
    }
    Ok(Foreign {
        known,
        its: its.clone(),
        folder,
    })
}

impl Foreign {
    /// Its adapter, held to the bytes that were installed.
    ///
    /// # Errors
    ///
    /// `adapter-missing` and `adapter-differs`.
    pub(crate) fn adapter(&self) -> Result<Adapter, Fault> {
        let its = &self.its;
        let missing = |why: &str| {
            Fault::new(
                Word::AdapterMissing,
                format!(
                    "the release {} of `{}` {why}, so its projects are known and nothing here can \
                     work on them; ask the engine's owner for it, for no other engine is used",
                    its.release, its.engine
                ),
            )
        };
        let due = its
            .adapter
            .as_ref()
            .ok_or_else(|| missing("has no adapter"))?;
        let program = self.folder.join(ADAPTER);
        let is = sha256_of(&program)?.ok_or_else(|| missing("has lost its adapter"))?;
        if is != *due {
            return Err(Fault::new(
                Word::AdapterDiffers,
                format!(
                    "{} is {is}, and {due} was installed; restore it, for it is not started",
                    program.display()
                ),
            ));
        }
        if !files::may_run(&program)? {
            return Err(missing("has an adapter that may not be started"));
        }
        Ok(Adapter {
            program,
            words: vec!["--prefix"],
            prefix: self.folder.join(FILES),
            is_own: false,
        })
    }
}

impl Engines {
    /// Those of the installation `home`.
    ///
    /// # Errors
    ///
    /// What reading its choices refuses, `exists` for a folder of releases that is another's,
    /// and `unreadable`.
    pub(crate) fn of(home: &Home) -> Result<Self, Refusal> {
        let choices = home.choices()?;
        let releases = home.releases();
        let (own, bad) = if files::is_folder(&releases)? {
            Prefix::open(&releases)?.releases()?
        } else {
            (Vec::new(), Vec::new())
        };
        let mut unsound: Vec<_> = bad.into_iter().map(|one| (one.path, one.why)).collect();
        let mut others = Vec::new();
        for its in &choices.others {
            match foreign(home, its) {
                Ok(one) => others.push(one),
                Err(why) => unsound.push((home.path().join(below(its)), why)),
            }
        }
        Ok(Self {
            home: home.clone(),
            choices,
            own,
            others,
            unsound,
        })
    }

    /// The document of every release.
    pub(crate) fn known(&self) -> Vec<Known> {
        let own = self.own.iter().map(|one| &one.known);
        let others = self.others.iter().map(|one| &one.known);
        own.chain(others).cloned().collect()
    }

    /// The release `release` of the engine `engine`, when it is another's.
    pub(crate) fn foreign(&self, engine: &str, release: &str) -> Option<&Foreign> {
        self.others
            .iter()
            .find(|one| one.its.engine == engine && one.its.release == release)
    }

    /// The release that makes new projects of `engine`: the one `named`, or else the chosen one.
    ///
    /// # Errors
    ///
    /// `provider-missing` when neither is there.
    pub(crate) fn release<'its>(
        &'its self,
        engine: &str,
        named: Option<&'its str>,
    ) -> Result<&'its str, Refusal> {
        named
            .or_else(|| self.choices.release_of(engine))
            .ok_or_else(|| {
                let known: Vec<&str> = self.choices.engines().collect();
                Refusal::new(
                    Its::ProviderMissing,
                    format!(
                        "no release of `{}` is installed; there is `{}`, and none is used in its \
                         place",
                        engine.escape_debug(),
                        known.join("`, `")
                    ),
                )
            })
    }

    /// The SHA-256 of the document of the release `release` of `engine`, or none.
    pub(crate) fn document(&self, engine: &str, release: &str) -> String {
        let known = self.known();
        let its = known
            .into_iter()
            .find(|one| one.provider.engine == engine && one.provider.revision == release);
        its.map(|one| one.sha256).unwrap_or_default()
    }

    /// The refusal of a release that is not here, or is and is not trusted.
    fn gone(&self, engine: &str, release: &str) -> Refusal {
        let bad = self.unsound.iter().find(|(path, _)| {
            path.file_name().is_some_and(|name| name == release)
                && path
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name == engine)
        });
        let says = match bad {
            Some((path, why)) => format!("{} is there and not trusted: {why}", path.display()),
            None => format!(
                "the release {} of `{}` is not installed here; install it, for no other is used in \
                 its place",
                release.escape_debug(),
                engine.escape_debug()
            ),
        };
        Refusal::new(Its::ProviderMissing, says)
    }

    /// Holds the release `release` of `engine` to all that was installed of it, but for an
    /// adapter that it has not.
    ///
    /// # Errors
    ///
    /// `provider-missing`, and why it is not sound.
    pub(crate) fn sound(&self, engine: &str, release: &str) -> Result<(), Fault> {
        if engine == ENGINE {
            let its = self
                .own
                .iter()
                .find(|one| {
                    one.known.provider.engine == ENGINE && one.known.provider.revision == release
                })
                .ok_or_else(|| self.gone(engine, release))?;
            return Ok(its.prove()?);
        }
        let its = self
            .foreign(engine, release)
            .ok_or_else(|| self.gone(engine, release))?;
        if its.its.adapter.is_some() {
            its.adapter()?;
        }
        Ok(())
    }

    /// Holds the command in the installation to the bytes that were installed.
    ///
    /// # Errors
    ///
    /// `adapter-differs`.
    pub(crate) fn program(&self) -> Result<(), Fault> {
        let command = self.home.command();
        let is = sha256_of(&command)?.unwrap_or_default();
        if is == self.choices.program {
            if files::may_run(&command)? {
                return Ok(());
            }
            return Err(Fault::new(
                Word::AdapterMissing,
                format!(
                    "{} may not be started; give it back its mode, 555",
                    command.display()
                ),
            ));
        }
        Err(Fault::new(
            Word::AdapterDiffers,
            format!(
                "{} is {is}, and {} was installed; restore it",
                command.display(),
                self.choices.program
            ),
        ))
    }

    /// What answers for the release `release` of `engine`. The Rust engine's is this command
    /// itself, so that no other build of it can stand beside.
    ///
    /// # Errors
    ///
    /// `provider-missing`, `adapter-missing`, `adapter-differs` and why the release is not
    /// sound.
    pub(crate) fn adapter(&self, engine: &str, release: &str) -> Result<Adapter, Fault> {
        self.sound(engine, release)?;
        if engine == ENGINE {
            self.program()?;
            return Ok(Adapter {
                program: self.home.command(),
                words: vec!["adapter", "--prefix"],
                prefix: self.home.releases(),
                is_own: true,
            });
        }
        self.foreign(engine, release)
            .ok_or_else(|| self.gone(engine, release))?
            .adapter()
    }

    /// The project of the folder `start`, held to its release, and to its lock when it
    /// `is_locked`. `engine` is the one that is meant, when it is said.
    ///
    /// # Errors
    ///
    /// What `ignibyte_project::read` refuses.
    pub(crate) fn project(
        &self,
        start: &Path,
        engine: Option<&str>,
        is_locked: bool,
    ) -> Result<Reading, Refusal> {
        let known = self.known();
        let engines: Vec<String> = engine.map(str::to_owned).into_iter().collect();
        let target = host();
        let mut asked = Asked {
            start,
            known: &known,
            engines: &engines,
            root: None,
            tools: &[],
            target: &target,
        };
        let reading = recorded(&asked).map_err(|refusal| self.besides(refusal))?;
        if !is_locked {
            return Ok(reading);
        }
        let files = self
            .foreign(&reading.engine, &reading.revision)
            .filter(|its| its.known.provider.lock.at == Place::Provider)
            .map(|its| its.folder.join(FILES));
        asked.root = files.as_deref();
        read(&asked)
    }

    /// `refusal`, and what is here and was not trusted, when a release was missed or a mark is
    /// one that no release here explains.
    fn besides(&self, refusal: Refusal) -> Refusal {
        let word = refusal.word();
        let is_missed = matches!(word, Its::ProviderMissing | Its::Ambiguous);
        let Some((path, why)) = self.unsound.first().filter(|_| is_missed) else {
            return refusal;
        };
        let fault = Fault::from(refusal);
        Refusal::new(
            word,
            format!(
                "{}. {} is there and not trusted: {why}",
                fault.says(),
                path.display()
            ),
        )
    }
}
