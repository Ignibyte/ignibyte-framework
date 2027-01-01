//! `install`: an installation made in a folder of its own, or a release put into one. All is
//! looked at before anything is written, and nothing that is there is replaced.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_adapter::ENGINE;
use ignibyte_pair::Prefix;
use ignibyte_pair::files;
use ignibyte_pair::files::There;
use ignibyte_pair::hold;
use ignibyte_project::Known;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use ignibyte_project::bytes;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;

use crate::choices::Choices;
use crate::choices::Other;
use crate::engines;
use crate::engines::ADAPTER;
use crate::engines::DOCUMENT;
use crate::engines::FILES;
use crate::engines::LOCK;
use crate::fault::Fault;
use crate::fault::Word;
use crate::fault::usage;
use crate::home::BIN;
use crate::home::COMMAND;
use crate::home::FILE;
use crate::home::Home;
use crate::paths;

/// The most bytes of a release's document.
const MOST: u64 = 1024 * 1024;

/// The mode of the folder, and of those in it.
const PRIVATE: u32 = 0o700;

/// What `install` was given.
#[derive(Debug, Default)]
pub struct Given {
    /// The folder of the installation. The one this command stands in, when it is left out.
    pub home: Option<PathBuf>,
    /// A folder to put a link to the command in.
    pub link: Option<PathBuf>,
    /// The release's document.
    pub provider: PathBuf,
    /// The programs of a release of the Rust engine, by name.
    pub tools: Vec<(String, PathBuf)>,
    /// The adapter of another engine.
    pub adapter: Option<PathBuf>,
    /// The lock of a release that has one for all its projects.
    pub lock: Option<PathBuf>,
}

/// Another engine's release, as it is to be put in place.
struct Foreign {
    its: Other,
    document: Vec<u8>,
    adapter: Option<Vec<u8>>,
    /// Where its lock belongs among its files, and the bytes.
    lock: Option<(String, Vec<u8>)>,
}

/// Holds what was given of another engine's release to its document.
fn foreign(given: &Given, known: &Known) -> Result<Foreign, Fault> {
    let its = &known.provider;
    if !given.tools.is_empty() {
        return Err(usage(format!(
            "`--tool` is of the `{ENGINE}` engine; the programs of `{}` are its adapter's to hold",
            its.engine
        )));
    }
    let document = bytes(&given.provider, MOST)?.unwrap_or_default();
    if sha256(&document) != known.sha256 {
        return Err(Refusal::new(
            Its::Changed,
            format!(
                "{} changed while it was read; ask again",
                given.provider.display()
            ),
        )
        .into());
    }
    let lock = match (&its.lock.sha256, &given.lock) {
        (None, None) => None,
        (None, Some(_)) => {
            return Err(usage(
                "each project of this engine has a lock of its own; leave `--lock` out",
            ));
        }
        (Some(_), None) => {
            return Err(Refusal::new(
                Its::LockMissing,
                format!(
                    "the release has one lock for all its projects, `{}`; give it by `--lock`",
                    its.lock.path
                ),
            )
            .into());
        }
        (Some(due), Some(path)) => {
            let held = bytes(path, LOCK)?.ok_or_else(|| {
                Refusal::new(Its::LockMissing, format!("{} is not there", path.display()))
            })?;
            let is = sha256(&held);
            if is != *due {
                return Err(Refusal::new(
                    Its::LockDiffers,
                    format!("{} is {is}, and the release's is {due}", path.display()),
                )
                .into());
            }
            Some((its.lock.path.clone(), held))
        }
    };
    let adapter = given.adapter.as_deref().map(runnable).transpose()?;
    Ok(Foreign {
        its: Other {
            engine: its.engine.clone(),
            release: its.revision.clone(),
            document: known.sha256.clone(),
            adapter: adapter.as_deref().map(sha256),
        },
        document,
        adapter,
        lock,
    })
}

/// The bytes of the adapter at `path`, which may be started.
fn runnable(path: &Path) -> Result<Vec<u8>, Fault> {
    let missing = |why: &str| Fault::new(Word::AdapterMissing, format!("{} {why}", path.display()));
    let held = bytes(path, u64::from(u32::MAX))?.ok_or_else(|| missing("is not there"))?;
    if files::may_run(path)? {
        Ok(held)
    } else {
        Err(missing("may not be started"))
    }
}

/// Refuses `home` when what is there is not an installation of the command `program`, and says
/// what was chosen in one that is.
fn vacant(home: &Home, program: &str) -> Result<Option<Choices>, Refusal> {
    if !files::is_folder(home.path())? {
        return Ok(None);
    }
    let Some(said) = home.said()? else {
        // A killed call may have left the empty folder.
        return if files::names(home.path())?.is_empty() {
            Ok(None)
        } else {
            Err(files::taken(home.path()))
        };
    };
    let another = |path: &Path| {
        Refusal::new(
            Its::Exists,
            format!(
                "{} is of another build of this command, and is not replaced; install by the \
                 command that stands there, or in another folder",
                path.display()
            ),
        )
    };
    if said.choices.program != program {
        return Err(another(home.path()));
    }
    files::is_folder(&home.path().join(BIN))?;
    match sha256_of(&home.command())? {
        Some(is) if is != program => Err(another(&home.command())),
        _ => Ok(Some(said.choices)),
    }
}

/// Refuses the release `new` when another of its name was installed, by what `choices` say.
fn alike(choices: Option<&Choices>, new: &Other) -> Result<(), Refusal> {
    let there = choices.and_then(|choices| {
        choices
            .others
            .iter()
            .find(|one| one.engine == new.engine && one.release == new.release)
    });
    let is_other = there.is_some_and(|there| {
        there.document != new.document
            || (there.adapter.is_some() && new.adapter.is_some() && there.adapter != new.adapter)
    });
    if is_other {
        return Err(Refusal::new(
            Its::Exists,
            format!(
                "the release {} of `{}` is installed with another document or adapter, which is \
                 not replaced; find out which is its owner's",
                new.release, new.engine
            ),
        ));
    }
    Ok(())
}

/// Where the link to the command of `home` goes in the folder `link`, and whether it is there already.
fn linked(link: &Path, home: &Home) -> Result<(PathBuf, bool), Fault> {
    let command = home.command();
    let folder = paths::straight(link)?;
    if folder.starts_with(home.path()) {
        return Err(usage(format!(
            "{} is in the installation itself, where the command is no link; leave `--link` out",
            folder.display()
        )));
    }
    if !files::is_folder(&folder)? {
        return Err(usage(format!(
            "{} is no folder; make it, or leave `--link` out",
            folder.display()
        )));
    }
    let path = folder.join(COMMAND);
    match fs::read_link(&path) {
        Ok(to) if to == command => Ok((path, true)),
        Ok(_) => Err(files::taken(&path).into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok((path, false)),
        // It is there, and is no link.
        Err(error) if error.kind() == ErrorKind::InvalidInput => Err(files::taken(&path).into()),
        Err(error) => Err(Refusal::io("look at", &path)(error).into()),
    }
}

/// Whether the file `path` is there with `bytes`, and may be started when it is a program.
/// Anything else that has the name is refused.
fn is_there(path: &Path, bytes: &[u8], mode: u32) -> Result<bool, Refusal> {
    let Some(is) = sha256_of(path)? else {
        return Ok(false);
    };
    if is != sha256(bytes) {
        return Err(files::taken(path));
    }
    if mode == files::PROGRAM && !files::may_run(path)? {
        return Err(Refusal::new(
            Its::Exists,
            format!(
                "{} has the right bytes and may not be started, and is left as it is; give it \
                 back its mode, 555",
                path.display()
            ),
        ));
    }
    Ok(true)
}

/// Writes the new file `path`, or takes the one there when it is the same.
fn put(path: &Path, bytes: &[u8], mode: u32) -> Result<(), Refusal> {
    if is_there(path, bytes, mode)? {
        Ok(())
    } else {
        files::write(path, bytes, mode)
    }
}

/// Makes each folder of `below` in `root`, and gives the last.
fn folders(root: &Path, below: &str) -> Result<PathBuf, Refusal> {
    let mut path = root.to_owned();
    for part in below.split('/') {
        path.push(part);
        files::folder(&path, PRIVATE)?;
    }
    Ok(path)
}

impl Foreign {
    /// Each of its files, from the release's folder, with its bytes and its mode. The document
    /// is the last to be written.
    fn files(&self) -> Vec<(String, &[u8], u32)> {
        let mut all = Vec::new();
        if let Some((path, bytes)) = &self.lock {
            all.push((format!("{FILES}/{path}"), bytes.as_slice(), files::PLAIN));
        }
        if let Some(bytes) = &self.adapter {
            all.push((ADAPTER.to_owned(), bytes, files::PROGRAM));
        }
        all.push((DOCUMENT.to_owned(), &self.document, files::PLAIN));
        all
    }

    /// Refuses the release when something else has a place it needs. A folder that the
    /// installation does not tell of, as `is_known` says, is taken for what a killed call left
    /// only when all in it is this release's, byte for byte.
    fn free(&self, home: &Home, is_known: bool) -> Result<(), Refusal> {
        let below = engines::below(&self.its);
        let folder = home.path().join(&below);
        if !is_way_free(home.path(), &below)? {
            return Ok(());
        }
        // Its own files' folder is needed whether a lock goes into it or not.
        is_way_free(&folder, FILES)?;
        let all = self.files();
        for (path, bytes, mode) in &all {
            if let Some((above, _)) = path.rsplit_once('/') {
                is_way_free(&folder, above)?;
            }
            is_there(&folder.join(path), bytes, *mode)?;
        }
        if is_known {
            return Ok(());
        }
        let mut within = vec![String::new()];
        while let Some(above) = within.pop() {
            for name in files::names(&folder.join(&above))? {
                let path = format!("{above}{}", name.to_string_lossy());
                let is_folder = path == FILES
                    || all
                        .iter()
                        .any(|(one, ..)| one.starts_with(&format!("{path}/")));
                if is_folder {
                    within.push(format!("{path}/"));
                } else if !all.iter().any(|(one, ..)| *one == path) {
                    return Err(files::taken(&folder.join(path)));
                }
            }
        }
        Ok(())
    }

    /// Puts it in its place.
    fn settle(&self, home: &Home) -> Result<(), Refusal> {
        let folder = folders(home.path(), &engines::below(&self.its))?;
        folders(&folder, FILES)?;
        for (path, bytes, mode) in self.files() {
            if let Some((above, _)) = path.rsplit_once('/') {
                folders(&folder, above)?;
            }
            put(&folder.join(&path), bytes, mode)?;
        }
        files::sync(&folder)
    }
}

/// Whether the folder `below` is in `root`. A file or a link in the place of any part of it is
/// refused.
fn is_way_free(root: &Path, below: &str) -> Result<bool, Refusal> {
    let mut path = root.to_owned();
    for part in below.split('/') {
        path.push(part);
        if !files::is_folder(&path)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Refuses the release `known` of the Rust engine when something else has a place it needs, as
/// `ignibyte-pair` would once it is asked.
fn pair_free(home: &Home, known: &Known) -> Result<(), Refusal> {
    let releases = home.releases();
    if !files::is_folder(&releases)? || files::names(&releases)?.is_empty() {
        return Ok(());
    }
    let prefix = Prefix::open(&releases)?;
    let its = &known.provider;
    if !is_way_free(&releases, &its.engine)? {
        return Ok(());
    }
    let path = releases.join(&its.engine).join(&its.revision);
    if files::there(&path)? == There::Nothing {
        return Ok(());
    }
    let (sound, _) = prefix.releases()?;
    match sound.iter().find(|one| one.path == path) {
        Some(one) if one.known.sha256 == known.sha256 => one.prove(),
        _ => Err(files::taken(&path)),
    }
}

/// The folder that was asked for, or the one this command stands in.
fn place(given: &Given) -> Result<Home, Fault> {
    let Some(asked) = &given.home else {
        return Ok(Home::here()?);
    };
    let path = paths::straight(asked)?;
    paths::text(&path)?;
    if path.as_os_str().as_bytes().contains(&b':') {
        return Err(Refusal::new(
            Its::UnsafePath,
            format!(
                "{} has a `:`, which no folder in PATH can have",
                path.display()
            ),
        )
        .into());
    }
    let is_there = path.parent().is_some_and(Path::is_dir);
    if !is_there {
        return Err(usage(format!(
            "the folder that {} is to be made in is not there; make it first",
            path.display()
        )));
    }
    Ok(Home::at(&path))
}

/// The first `ignibyte` in `PATH`.
pub(crate) fn first() -> Option<PathBuf> {
    found(OsStr::new(COMMAND))
}

/// The first program `name` in `PATH`.
pub(crate) fn found(name: &OsStr) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let mut all = env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name));
    all.find(|path| path.is_file() && files::may_run(path).unwrap_or_default())
}

/// Installs what was `given`, and says what is there now.
///
/// # Errors
///
/// `exists` for what is another's, `unsafe-path` for a link in any part of a path, `usage`,
/// `busy`, and what the release's document, programs, lock or adapter are refused for. Nothing
/// is written before all of it is held.
pub fn install(given: &Given) -> Result<Vec<String>, Fault> {
    let home = place(given)?;
    let known = Known::open(&given.provider)?;
    let its = &known.provider;
    let other = if its.engine == ENGINE {
        if given.adapter.is_some() || given.lock.is_some() {
            return Err(usage(format!(
                "this command is the adapter of `{ENGINE}` itself, and each of its projects has a \
                 lock; leave `--adapter` and `--lock` out"
            )));
        }
        hold(&known, &given.tools)?;
        None
    } else {
        Some(foreign(given, &known)?)
    };
    let itself = env::current_exe().map_err(Refusal::io("find", Path::new(COMMAND)))?;
    let program = fs::read(&itself).map_err(Refusal::io("read", &itself))?;
    let digest = sha256(&program);
    let command = home.command();
    let new = other.as_ref().map(|new| &new.its);
    let look = || -> Result<(), Refusal> {
        let choices = vacant(&home, &digest)?;
        new.map_or(Ok(()), |new| alike(choices.as_ref(), new))?;
        // What will be written in the end is one that a reader takes, before anything is.
        let mut next = choices
            .clone()
            .unwrap_or_else(|| Choices::new(digest.clone()));
        next.install(&its.engine, &its.revision, new);
        next.to_text()?;
        is_there(&command, &program, files::PROGRAM)?;
        match &other {
            Some(new) => {
                let of = |one: &Other| (one.engine.clone(), one.release.clone());
                let is_known = choices.is_some_and(|choices| {
                    choices.others.iter().any(|one| of(one) == of(&new.its))
                });
                new.free(&home, is_known)
            }
            None => pair_free(&home, &known),
        }
    };
    look()?;
    let link = given
        .link
        .as_deref()
        .map(|link| linked(link, &home))
        .transpose()?;

    files::folder(home.path(), PRIVATE)?;
    let held = home.hold()?;
    // Another may have written until it was held.
    look()?;
    if home.said()?.is_none() {
        let text = Choices::new(digest.clone()).to_text()?;
        files::write(&home.path().join(FILE), text.as_bytes(), files::PLAIN)?;
    }
    folders(home.path(), BIN)?;
    put(&command, &program, files::PROGRAM)?;
    match &other {
        Some(new) => new.settle(&home)?,
        None => {
            ignibyte_pair::install(&home.releases(), &given.provider, &given.tools)?;
        }
    }
    home.change(|choices| choices.install(&its.engine, &its.revision, new))?;
    drop(held);
    if let Some((path, false)) = &link {
        symlink(&command, path).map_err(|error| {
            if error.kind() == ErrorKind::AlreadyExists {
                files::taken(path)
            } else {
                Refusal::io("link", path)(error)
            }
        })?;
    }
    said(&home, &known, link.map(|(path, _)| path).as_deref())
}

/// What is there after an installation.
fn said(home: &Home, known: &Known, link: Option<&Path>) -> Result<Vec<String>, Fault> {
    let its = &known.provider;
    let command = home.command();
    let mut lines = vec![
        format!("the command is {}", command.display()),
        format!("`{}` {} is installed", its.engine, its.revision),
    ];
    let choices = home.choices()?;
    let chosen = choices.release_of(&its.engine).unwrap_or_default();
    lines.push(if !choices.may_make(&its.engine, &its.revision) {
        format!(
            "it has no adapter: projects of `{}` are known, and none can be made or worked on",
            its.engine
        )
    } else if its.engine != ENGINE {
        format!(
            "it makes no new project: this command has no native procedure to see `{engine}` at \
             work, so it is not qualified; the `{engine}` projects that are there are worked on by it",
            engine = its.engine
        )
    } else if chosen == its.revision {
        format!(
            "it is chosen for new `{}` projects, and makes one only while it is qualified on this \
             machine, which `ignibyte qualify` sees to",
            its.engine
        )
    } else {
        format!(
            "{chosen} stays chosen for new `{engine}` projects; once `ignibyte qualify` has seen \
             this one work on this machine, `configure --flavor {engine} --release {}` chooses it",
            its.revision,
            engine = its.engine
        )
    });
    if let Some(link) = link {
        lines.push(format!("{} leads to it", link.display()));
    }
    let is_first = |path: &PathBuf| fs::canonicalize(path).is_ok_and(|path| path == command);
    match first() {
        Some(path) if is_first(&path) => {}
        Some(path) => lines.push(format!(
            "`ignibyte` in PATH is {}, and is left as it is",
            path.display()
        )),
        None => lines.push("no `ignibyte` is in PATH".to_owned()),
    }
    lines.push(format!(
        "`eval \"$({} env)\"` makes it the one of a shell, and of a client started there",
        paths::quoted(&command).display()
    ));
    Ok(lines)
}
