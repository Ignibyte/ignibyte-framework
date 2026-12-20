//! What each of an app's paths is to a run, and the phases that may write
//! it.

#[cfg(kani)]
mod proofs;

use crate::phase::Phase;

/// What a path of the app is to a run.
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// The runs' own records.
    Record,
    /// What a reader reads.
    Prose,
    /// The drafts of pages, which are no part of the app.
    Draft,
    /// The specs: what each change promises.
    Promise,
    /// The product model and its scenarios.
    Model,
    /// What measures the change: the clients' rules, the toolchain, the
    /// lints, the formats, and the scripts the checks run.
    Ruler,
    /// The app.
    App,
}

/// The folder of the records.
const RECORD: &str = "runs/";

/// The folder of the specs.
const PROMISE: &str = "specs/";

/// The folder and the file a reader reads.
const PROSE: (&str, &str) = ("docs/", "README.md");

/// The file that says what `ignibyte` lacks or has wrong. It is found at any
/// moment, so it is prose; it tells a reader of the app nothing, so it is no
/// document of a run's.
pub const GAPS: &str = "GAPS.md";

/// The folder of the drafts.
const DRAFT: &str = "vibe/";

/// The folders of the product model and of its scenarios.
const MODEL: [&str; 2] = ["product/", "tests/product/"];

/// The folders that measure the app.
const RULERS: [&str; 5] = [".agents/", ".cargo/", ".claude/", ".codex/", ".github/"];

/// The files that measure it, at its root.
const RULER: [&str; 12] = [
    ".clippy.toml",
    ".rustfmt.toml",
    "AGENTS.md",
    "CLAUDE.md",
    "Cargo.toml",
    "clippy.toml",
    "package.json",
    "rust-toolchain",
    "rust-toolchain.toml",
    "rustfmt.toml",
    "tsconfig.json",
    "vite.config.ts",
];

/// The files, in any folder, that decide what git holds: a file git does not
/// hold is in no tree.
const HIDERS: [&str; 2] = [".gitattributes", ".gitignore"];

impl Area {
    /// What the app's file `path` is, by its path in the app, with `/`
    /// between its folders.
    #[must_use]
    pub fn of(path: &str) -> Self {
        let within = |folders: &[&str]| folders.iter().any(|folder| path.starts_with(folder));
        let name = path.rsplit('/').next().unwrap_or(path);
        if HIDERS.contains(&name) || RULER.contains(&path) || within(&RULERS) {
            Self::Ruler
        } else if within(&[RECORD]) {
            Self::Record
        } else if prose(path) || within(&[PROSE.0]) {
            Self::Prose
        } else if within(&[DRAFT]) {
            Self::Draft
        } else if within(&[PROMISE]) {
            Self::Promise
        } else if within(&MODEL) {
            Self::Model
        } else {
            Self::App
        }
    }

    /// Whether a file of it is part of the app's tree, which code passes on
    /// and every later phase is held to. Prose may follow the tests, a draft is
    /// of a page that is not there yet, the
    /// promise has a hash of its own, and a record grows as the run does.
    #[must_use]
    pub const fn counted(self) -> bool {
        matches!(self, Self::Model | Self::Ruler | Self::App)
    }

    /// Whether a run at `phase` may write it. A ruler also needs the spec to
    /// name it.
    #[must_use]
    pub const fn written_at(self, phase: Phase) -> bool {
        match self {
            Self::Record => false,
            Self::Prose | Self::Draft => true,
            Self::Promise => matches!(phase, Phase::Plan),
            Self::Model => matches!(phase, Phase::Plan | Phase::Code),
            Self::Ruler | Self::App => matches!(phase, Phase::Code),
        }
    }
}

/// Whether `path` is a Markdown file at the app's top, `README.md`, `GAPS.md`
/// or any other a reader reads. The clients' rules there, `AGENTS.md` and
/// `CLAUDE.md`, are rulers, and [`Area::of`] asks of them first.
fn prose(path: &str) -> bool {
    let markdown = path
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("md"));
    path == PROSE.1 || path == GAPS || (!path.contains('/') && markdown)
}
