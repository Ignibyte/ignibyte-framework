//! One release in its place: its document and its programs.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Known;
use ignibyte_project::Refusal;
use ignibyte_project::Tool;
use ignibyte_project::Word;
use ignibyte_project::host;
use ignibyte_project::is_hex;
use ignibyte_project::sha256_of;

use crate::files;

/// The folder of a release's programs. They stand side by side, for one finds the other there.
pub(crate) const PROGRAMS: &str = "bin";

/// The end of a document's name.
pub(crate) const DOCUMENT: &str = ".json";

/// How many digits a SHA-256 has.
const DIGEST: usize = 64;

/// The programs of a release: the generator, and the gate it starts from beside itself.
const PAIR: [&str; 2] = ["ignibyte", "ignibyte-gates"];

/// A release that is installed. Its document is the one that was installed, by its hash.
#[derive(Debug, Clone)]
pub struct Release {
    /// What it is.
    pub known: Known,
    /// Its folder.
    pub path: PathBuf,
}

/// The SHA-256 that the file name `name` of a document tells, if it is one's.
pub(crate) fn told(name: &str) -> Option<&str> {
    name.strip_suffix(DOCUMENT)
        .filter(|told| is_hex(told, DIGEST))
}

/// The SHA-256 of `tool`'s build for this machine.
///
/// # Errors
///
/// `tool-unpinned`, when the release has none.
pub(crate) fn build<'known>(
    known: &'known Known,
    tool: &'known Tool,
) -> Result<&'known str, Refusal> {
    let host = host();
    let build = tool.builds.iter().find(|build| build.target == host);
    build.map(|build| build.sha256.as_str()).ok_or_else(|| {
        Refusal::new(
            Word::ToolUnpinned,
            format!(
                "the release {} of `{}` has no build of `{}` for {host}; ask its owner for a \
                 document that has",
                known.provider.revision, known.provider.engine, tool.name
            ),
        )
    })
}

/// Holds the release to be exactly the pair, each with a build for this machine. A document may
/// be valid with fewer programs, and then one would start beside a sibling nobody vouched for.
///
/// # Errors
///
/// `tool-unpinned`, by the program's name, and `usage` for a program more.
pub(crate) fn paired(known: &Known) -> Result<(), Refusal> {
    let its = &known.provider;
    for tool in &its.tools {
        build(known, tool)?;
    }
    for due in PAIR {
        if !its.tools.iter().any(|tool| tool.name == due) {
            return Err(Refusal::new(
                Word::ToolUnpinned,
                format!(
                    "the release {} of `{}` says nothing of `{due}`, and the pair is used whole or \
                     not at all; ask its owner for a document that names both",
                    its.revision, its.engine
                ),
            ));
        }
    }
    match its
        .tools
        .iter()
        .find(|tool| !PAIR.contains(&tool.name.as_str()))
    {
        None => Ok(()),
        Some(tool) => Err(Refusal::new(
            Word::Usage,
            format!(
                "the release {} of `{}` has `{}` beside the pair, and only the pair is installed \
                 and started here",
                its.revision, its.engine, tool.name
            ),
        )),
    }
}

/// Every entry of the folder `path` of the release `known`, each before the folder it is in,
/// once each is proven to be the release's own by its bytes. A program that is gone is no
/// fault.
///
/// # Errors
///
/// `exists`, `tool-differs` and `unsafe-path`, for what may be someone's.
pub(crate) fn own(known: &Known, path: &Path) -> Result<Vec<PathBuf>, Refusal> {
    let mut all = Vec::new();
    for name in files::names(path)? {
        let its = path.join(&name);
        if name == PROGRAMS {
            programs(known, &its, &mut all)?;
            continue;
        }
        let is_document = name.to_str().and_then(told) == Some(&known.sha256);
        if !is_document || sha256_of(&its)?.as_ref() != Some(&known.sha256) {
            return Err(files::taken(&its));
        }
        files::alone(&its)?;
        all.push(its);
    }
    all.push(path.to_owned());
    Ok(all)
}

/// The programs in the folder `path`, and it, into `all`, once each is proven.
fn programs(known: &Known, path: &Path, all: &mut Vec<PathBuf>) -> Result<(), Refusal> {
    if !files::is_folder(path)? {
        return Err(files::taken(path));
    }
    for name in files::names(path)? {
        let its = path.join(&name);
        let mut tools = known.provider.tools.iter();
        let tool = tools
            .find(|tool| name.to_str() == Some(&tool.name))
            .ok_or_else(|| files::taken(&its))?;
        if sha256_of(&its)?.as_deref() != Some(build(known, tool)?) {
            return Err(Refusal::new(
                Word::ToolDiffers,
                format!(
                    "{} has other bytes than the release's, so it may be someone's work; nothing \
                     was deleted, so look at it",
                    its.display()
                ),
            ));
        }
        files::alone(&its)?;
        all.push(its);
    }
    all.push(path.to_owned());
    Ok(())
}

impl Release {
    /// The release in the folder `path`, which is there.
    ///
    /// # Errors
    ///
    /// `exists` for a folder that is no release's, `provider-differs` for a document that was
    /// changed or stands elsewhere than it says, and what reading one refuses.
    pub(crate) fn at(path: &Path) -> Result<Self, Refusal> {
        if !files::is_folder(path)? {
            return Err(Refusal::new(
                Word::ProviderMissing,
                format!("{} is not there", path.display()),
            ));
        }
        let names = files::names(path)?;
        let mut documents = names.iter().filter_map(|name| told(name.to_str()?));
        let (Some(sha256), None) = (documents.next(), documents.next()) else {
            return Err(files::taken(path));
        };
        let file = path.join(format!("{sha256}{DOCUMENT}"));
        let known = Known::open(&file)?;
        let its = &known.provider;
        let place = Path::new(&its.engine).join(&its.revision);
        if known.sha256 != sha256 || !path.ends_with(place) {
            return Err(Refusal::new(
                Word::ProviderDiffers,
                format!(
                    "{} is not the document that was installed there; what it says is not trusted, \
                     so look at who changed it",
                    file.display()
                ),
            ));
        }
        Ok(Self {
            known,
            path: path.to_owned(),
        })
    }

    /// Its document.
    pub(crate) fn document(&self) -> PathBuf {
        self.path.join(format!("{}{DOCUMENT}", self.known.sha256))
    }

    /// Where its program `name` is.
    fn program(&self, name: &str) -> PathBuf {
        self.path.join(PROGRAMS).join(name)
    }

    /// Each of its programs, by name, and where it is.
    #[must_use]
    pub fn programs(&self) -> BTreeMap<&str, PathBuf> {
        let tools = self.known.provider.tools.iter();
        tools
            .map(|tool| (tool.name.as_str(), self.program(&tool.name)))
            .collect()
    }

    /// Holds one program to the document: a normal file with its very bytes, that may be run.
    fn held(&self, tool: &Tool) -> Result<(), Refusal> {
        let due = build(&self.known, tool)?;
        let path = self.program(&tool.name);
        let missing = || {
            Refusal::new(
                Word::ToolMissing,
                format!(
                    "{} is not there; remove the release and install it again",
                    path.display()
                ),
            )
        };
        if !files::is_folder(&self.path.join(PROGRAMS))? {
            return Err(missing());
        }
        let is = sha256_of(&path)?.ok_or_else(missing)?;
        let differs = |how: String| {
            Refusal::new(
                Word::ToolDiffers,
                format!(
                    "{} {how}; no program of the release was started, so find out what put it there",
                    path.display()
                ),
            )
        };
        if is != due {
            return Err(differs(format!("is {is}, and the release's is {due}")));
        }
        if !files::may_run(&path)? {
            return Err(differs(
                "has the release's bytes, and this user may not start it".to_owned(),
            ));
        }
        Ok(())
    }

    /// Holds both programs to the document, whichever is wanted.
    ///
    /// # Errors
    ///
    /// `tool-unpinned` and `usage` when it is not exactly the pair; `tool-missing`,
    /// `tool-differs`, `unsafe-path` and `unreadable`.
    pub fn prove(&self) -> Result<(), Refusal> {
        paired(&self.known)?;
        self.known
            .provider
            .tools
            .iter()
            .try_for_each(|tool| self.held(tool))
    }
}
