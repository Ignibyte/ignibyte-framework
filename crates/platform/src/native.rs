//! What is really used here: the host, and each native tool that makes, builds and checks a
//! project, by its bytes.

use std::collections::BTreeMap;
use std::env;
use std::env::consts;
use std::fs;
use std::fs::File;
use std::io::ErrorKind;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use ignibyte_adapter::HANDED;
use ignibyte_adapter::find;
use ignibyte_project::Refusal;
use ignibyte_project::Word;
use ignibyte_project::sha256;
use ignibyte_project::sha256_of;
use serde::Deserialize;
use serde::Serialize;

/// The tools that are looked for in `PATH`. The compiler calls the last two.
const TOOLS: [&str; 7] = ["rustc", "cargo", "node", "npm", "git", "cc", "ld"];

/// npm's own package, which `npm` in `PATH` may only lead to, and where it is beside node.
const PACKAGE: &str = "npm-package";
const BESIDE: &str = "lib/node_modules/npm";

/// The toolchain that rustc and cargo lead to, among the tools.
const TOOLCHAIN: &str = "toolchain";

/// The variable by which rustup is told of a toolchain, as a project's own file tells it.
const CHANNEL: &str = "RUSTUP_TOOLCHAIN";

/// The browsers that the recipes' Playwright runs, and the folder each has before its number.
const BROWSERS: [(&str, &str); 2] = [
    ("chromium", "chromium-"),
    ("chromium-headless-shell", "chromium_headless_shell-"),
];

/// Where Playwright keeps its browsers: what this variable says, or this folder of `HOME`.
const KEPT: &str = "PLAYWRIGHT_BROWSERS_PATH";
const CACHE: &str = ".cache/ms-playwright";

/// The files of a project by which another compiler, or another way to call it, is selected.
const SELECTORS: [&str; 5] = [
    "rust-toolchain",
    "rust-toolchain.toml",
    ".cargo/config",
    ".cargo/config.toml",
    ".cargo/config.local.toml",
];

/// The one of them that the recipe writes, so that a starter has none.
const WRITTEN: &str = "rust-toolchain.toml";

/// The names of cargo's settings in a folder.
const SETTINGS: [&str; 2] = ["config", "config.toml"];

/// What of a toolchain is its programs and its libraries.
const PARTS: [&str; 2] = ["bin", "lib"];

/// The file that names a Linux machine, and the one that names its system.
const MACHINE: &str = "/etc/machine-id";
const SYSTEM: &str = "/etc/os-release";

/// How many bytes say what a program is for.
const HEAD: usize = 20;

/// The machine a qualification is of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Host {
    /// The system and the processor, as a release's document names them.
    pub(crate) target: String,
    /// The system's own name and version.
    pub(crate) system: String,
    /// The SHA-256 of a text with the machine's id, which does not tell the id.
    pub(crate) machine: String,
}

/// A native tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tool {
    /// Its name.
    pub(crate) name: String,
    /// The file that is used, or the folder, with no link in it.
    pub(crate) path: PathBuf,
    /// The SHA-256 of its bytes, or of every file in the folder.
    pub(crate) sha256: String,
    /// What it says its version is.
    pub(crate) version: String,
}

/// Whether the file `path` is a native program of this host, by its first bytes. A script is none.
///
/// # Errors
///
/// `unreadable`, and `target-missing` on a host whose programs this does not know.
pub(crate) fn is_native(path: &Path) -> Result<bool, Refusal> {
    let machine: [u8; 2] = match (consts::OS, consts::ARCH) {
        ("linux", "x86_64") => [62, 0],
        ("linux", "aarch64") => [183, 0],
        (system, processor) => {
            return Err(Refusal::new(
                Word::Usage,
                format!("a native program of {system} on {processor} is not known here yet"),
            ));
        }
    };
    let mut head = [0_u8; HEAD];
    let read = File::open(path).and_then(|mut file| file.read_exact(&mut head));
    match read {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(false),
        Err(error) => return Err(Refusal::io("read", path)(error)),
    }
    // ELF, of 64 bits, in the processor's order of bytes; and the processor it is for.
    Ok(head.starts_with(b"\x7fELF\x02\x01") && head.ends_with(&machine))
}

impl Host {
    /// This one.
    ///
    /// # Errors
    ///
    /// `unreadable` when the machine or its system has no name.
    pub(crate) fn here() -> Result<Self, Refusal> {
        let read = |path: &str| {
            fs::read_to_string(path).map_err(|error| Refusal::io("read", Path::new(path))(error))
        };
        let system = read(SYSTEM)?;
        let field = |name: &str| {
            let its = system.lines().find_map(|line| line.strip_prefix(name));
            its.unwrap_or_default().trim_matches('"').to_owned()
        };
        let machine = read(MACHINE)?;
        Ok(Self {
            target: ignibyte_project::host(),
            system: format!("{} {}", field("ID="), field("VERSION_ID=")),
            machine: sha256(format!("ignibyte.qualification/1\0{}", machine.trim()).as_bytes()),
        })
    }
}

/// What selects the compiler of a project: its own files, and cargo's settings in the folders
/// above it and in cargo's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    /// Each file of the project's that is there, with its SHA-256.
    pub(crate) files: BTreeMap<String, String>,
    /// The SHA-256 of each file above it that cargo reads too, the nearest first.
    pub(crate) above: Vec<String>,
}

/// Each of the files that select a compiler, in the folder `root`.
fn selectors(root: &Path) -> Result<BTreeMap<String, String>, Refusal> {
    let mut files = BTreeMap::new();
    for name in SELECTORS {
        if let Some(sha256) = sha256_of(&root.join(name))? {
            files.insert(name.to_owned(), sha256);
        }
    }
    Ok(files)
}

/// The settings that cargo reads for a project in the folder `into`, beside its own.
fn above(into: &Path) -> Result<Vec<String>, Refusal> {
    let home = env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(Path::new(&env::var_os("HOME")?).join(".cargo")));
    let folders = into.ancestors().map(|folder| folder.join(".cargo"));
    let mut all: Vec<PathBuf> = folders.collect();
    // A folder that is above the project too is read once.
    all.extend(home.filter(|home| !all.contains(home)));
    let mut read = Vec::new();
    for folder in all {
        for name in SETTINGS {
            read.extend(sha256_of(&folder.join(name))?);
        }
    }
    Ok(read)
}

impl Selection {
    /// That of the project `root` in the folder `into`.
    ///
    /// # Errors
    ///
    /// `unreadable`, and `unsafe-path` for one of the files that is a link.
    pub(crate) fn of(root: &Path, into: &Path) -> Result<Self, Refusal> {
        Ok(Self {
            files: selectors(root)?,
            above: above(into)?,
        })
    }

    /// What would select another compiler for a new project in `into`, made from `starter` when
    /// one is given.
    ///
    /// # Errors
    ///
    /// What [`Selection::of`] refuses.
    pub(crate) fn differs(
        &self,
        into: &Path,
        starter: Option<&Path>,
    ) -> Result<Option<String>, Refusal> {
        if above(into)? != self.above {
            return Ok(Some(format!("cargo's settings above {}", into.display())));
        }
        let Some(starter) = starter else {
            return Ok(None);
        };
        let given = selectors(starter)?;
        let is_due = |name: &&str| {
            let (given, kept) = (given.get(*name), self.files.get(*name));
            given == kept || (*name == WRITTEN && given.is_none())
        };
        let other = SELECTORS.into_iter().find(|name| !is_due(name));
        Ok(other.map(|name| format!("`{name}` of the starter {}", starter.display())))
    }
}

/// The program at `path` with `arguments` in the folder `at`, with the environment that an
/// operation's programs have, as far as it has to do with which tool is used.
pub(crate) fn command(path: &Path, arguments: &[&str], at: &Path) -> Command {
    let mut command = Command::new(path);
    command
        .args(arguments)
        .current_dir(at)
        .env_clear()
        // No toolchain is fetched to be looked at.
        .env("RUSTUP_AUTO_INSTALL", "0")
        .stdin(Stdio::null());
    for name in HANDED.iter().chain(&["PATH"]) {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// The first line that the program at `path` says when it is given `arguments` in `at`.
fn said(path: &Path, arguments: &[&str], at: At<'_>) -> Result<String, Refusal> {
    let mut command = command(path, arguments, at.folder);
    if let Some(toolchain) = at.toolchain {
        command.env(CHANNEL, toolchain);
    }
    let output = command.output().map_err(Refusal::io("start", path))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let line = text.lines().next().unwrap_or_default().trim().to_owned();
    if output.status.success() && !line.is_empty() {
        return Ok(line);
    }
    Err(Refusal::new(
        Word::ToolMissing,
        format!(
            "`{} {}` did not answer in {}; nothing is installed for it",
            path.display(),
            arguments.join(" "),
            at.folder.display()
        ),
    ))
}

/// Where the tools are asked.
#[derive(Debug, Clone, Copy)]
pub(crate) struct At<'its> {
    /// The folder they are asked in.
    pub(crate) folder: &'its Path,
    /// The toolchain that a project would select there. None in the project, whose file says it.
    pub(crate) toolchain: Option<&'its str>,
}

/// Adds the files below `folder` to `into`, each with its SHA-256, or where a link leads.
fn files(root: &Path, folder: &Path, into: &mut Vec<String>) -> Result<(), Refusal> {
    for entry in fs::read_dir(folder).map_err(Refusal::io("read", folder))? {
        let path = entry.map_err(Refusal::io("read", folder))?.path();
        let its = fs::symlink_metadata(&path).map_err(Refusal::io("look at", &path))?;
        if its.is_dir() {
            files(root, &path, into)?;
            continue;
        }
        let holds = if its.is_symlink() {
            let to = fs::read_link(&path).map_err(Refusal::io("read", &path))?;
            to.display().to_string()
        } else {
            sha256_of(&path)?.unwrap_or_default()
        };
        let below = path.strip_prefix(root).unwrap_or(&path);
        into.push(format!("{}\0{holds}\n", below.display()));
    }
    Ok(())
}

/// The SHA-256 of every file in the folders `parts` of `root`.
fn all_of(root: &Path, parts: &[&str]) -> Result<String, Refusal> {
    let mut all = Vec::new();
    for part in parts {
        files(root, &root.join(part), &mut all)?;
    }
    all.sort();
    Ok(sha256(all.concat().as_bytes()))
}

/// The refusal of a tool that is not there.
fn missing(name: &str) -> Refusal {
    Refusal::new(
        Word::ToolMissing,
        format!("there is no `{name}` here, and none is installed"),
    )
}

/// The tool `name`, which is used at `at`.
fn tool(name: &str, at: At<'_>) -> Result<Tool, Refusal> {
    let found = find(name).ok_or_else(|| missing(name))?;
    let path = fs::canonicalize(&found).map_err(Refusal::io("find", &found))?;
    Ok(Tool {
        name: name.to_owned(),
        sha256: sha256_of(&path)?.ok_or_else(|| missing(name))?,
        version: said(&found, &["--version"], at)?,
        path,
    })
}

/// npm's own package: the one that the file `npm` is in, or the one beside `node`.
fn package(npm: &Tool, node: &Tool) -> Result<Tool, Refusal> {
    let is_package = |folder: &&Path| folder.join("package.json").is_file();
    let its = npm.path.ancestors().skip(1).find(is_package);
    let beside = node.path.ancestors().nth(2).map(|root| root.join(BESIDE));
    let path = its
        .map(Path::to_owned)
        .or_else(|| beside.filter(|folder| is_package(&folder.as_path())))
        .ok_or_else(|| missing(PACKAGE))?;
    Ok(Tool {
        name: PACKAGE.to_owned(),
        version: npm.version.clone(),
        sha256: all_of(&path, &[""])?,
        path,
    })
}

/// The folder of the toolchain that `rustc` leads to at `at`.
pub(crate) fn sysroot(at: At<'_>) -> Result<PathBuf, Refusal> {
    let rustc = find("rustc").ok_or_else(|| missing("rustc"))?;
    let root = PathBuf::from(said(&rustc, &["--print", "sysroot"], at)?);
    fs::canonicalize(&root).map_err(Refusal::io("find", &root))
}

/// The last name of `path`.
fn last(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Each native tool that is used at `at`, npm's package, and the toolchain with its programs, its
/// libraries and the compiled standard library.
///
/// # Errors
///
/// `tool-missing` and `unreadable`.
pub(crate) fn tools(at: At<'_>) -> Result<Vec<Tool>, Refusal> {
    let mut all = Vec::new();
    for name in TOOLS {
        all.push(tool(name, at)?);
    }
    let named = |name: &str| {
        let its = all.iter().find(|one: &&Tool| one.name == name);
        its.ok_or_else(|| missing(name))
    };
    let package = package(named("npm")?, named("node")?)?;
    all.push(package);
    let root = sysroot(at)?;
    all.push(Tool {
        name: TOOLCHAIN.to_owned(),
        version: last(&root),
        sha256: all_of(&root, &PARTS)?,
        path: root,
    });
    Ok(all)
}

/// The name that rustup has for the toolchain among `tools`.
pub(crate) fn channel(tools: &[Tool]) -> Option<&str> {
    let its = tools.iter().find(|one| one.name == TOOLCHAIN);
    its.map(|one| one.version.as_str())
}

/// Each browser of the number `number`, by all of its folder, where Playwright keeps them now.
///
/// # Errors
///
/// `tool-missing` when one is not there, and `unreadable`.
pub(crate) fn browsers(number: &str) -> Result<Vec<Tool>, Refusal> {
    let home = || Some(Path::new(&env::var_os("HOME")?).join(CACHE));
    let kept = env::var_os(KEPT).map(PathBuf::from).or_else(home);
    let kept = kept.ok_or_else(|| missing("chromium"))?;
    let mut all = Vec::new();
    for (name, folder) in BROWSERS {
        let path = kept.join(format!("{folder}{number}"));
        if !path.is_dir() {
            return Err(missing(&format!("{name} {number}")));
        }
        let path = fs::canonicalize(&path).map_err(Refusal::io("find", &path))?;
        all.push(Tool {
            name: name.to_owned(),
            version: number.to_owned(),
            sha256: all_of(&path, &[""])?,
            path,
        });
    }
    Ok(all)
}

/// The number of the browsers among `tools`.
pub(crate) fn number(tools: &[Tool]) -> Option<&str> {
    let (first, _) = BROWSERS[0];
    let its = tools.iter().find(|one| one.name == first);
    its.map(|one| one.version.as_str())
}

/// The number in the path `program` of the first browser's program.
pub(crate) fn numbered(program: &Path) -> Option<String> {
    let (_, folder) = BROWSERS[0];
    program.ancestors().find_map(|path| {
        let name = path.file_name()?.to_str()?;
        name.strip_prefix(folder).map(str::to_owned)
    })
}
