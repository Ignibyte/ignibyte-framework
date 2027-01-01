//! `ignibyte.request/1`: read whole, and held to its operation before anything is looked at.

use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use serde::Deserialize;
use serde_json::Value;

use crate::fault::Fault;
use crate::fault::Word;
use crate::operation;

/// The schema of a request.
const SCHEMA: &str = "ignibyte.request/1";

/// The most bytes a request has.
pub const MOST: u64 = 1024 * 1024;

/// The longest `id`.
const LONGEST: usize = 128;

/// What may be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    /// What there is.
    Discover,
    /// A new app, recorded.
    Create,
    /// A recipe run.
    Scaffold,
    /// The app's program built.
    Build,
    /// The app's own gate.
    Check,
    /// A change worked as a run.
    Workflow,
}

/// Each operation: its name, the fields it takes and those it needs.
const OPERATIONS: [(&str, Operation, &[&str], &[&str]); 6] = [
    (
        "discover",
        Operation::Discover,
        &["engine", "project", "release", "help", "prerequisites"],
        &[],
    ),
    (
        "create",
        Operation::Create,
        &["engine", "into", "name", "release", "starter", "offline"],
        &["engine", "into", "name", "release"],
    ),
    (
        "scaffold",
        Operation::Scaffold,
        &["engine", "project", "arguments", "preview"],
        &["engine", "project", "arguments"],
    ),
    (
        "build",
        Operation::Build,
        &["engine", "project", "offline"],
        &["engine", "project"],
    ),
    (
        "check",
        Operation::Check,
        &["engine", "project"],
        &["engine", "project"],
    ),
    (
        "workflow",
        Operation::Workflow,
        &["engine", "project", "arguments"],
        &["engine", "project", "arguments"],
    ),
];

/// The names of the operations.
pub(crate) fn operations() -> impl Iterator<Item = &'static str> {
    OPERATIONS.iter().map(|(name, ..)| *name)
}

/// A request, with the fields of every operation.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    /// `ignibyte.request/1`, which was read before.
    #[serde(rename = "schema")]
    _schema: String,
    /// The caller's own name for it, which the answer repeats.
    pub(crate) id: String,
    /// What is asked for.
    pub(crate) operation: String,
    /// The engine the caller means.
    pub(crate) engine: Option<String>,
    /// A folder of the project.
    pub(crate) project: Option<PathBuf>,
    /// The folder a new app's folder is made in.
    pub(crate) into: Option<PathBuf>,
    /// The new app's name.
    pub(crate) name: Option<String>,
    /// The release, by its whole commit.
    pub(crate) release: Option<String>,
    /// A checkout of the starter, in place of the download.
    pub(crate) starter: Option<PathBuf>,
    /// Whether no network is to be used.
    pub(crate) offline: Option<bool>,
    /// Whether nothing is to be written.
    pub(crate) preview: Option<bool>,
    /// What the release's program is given.
    pub(crate) arguments: Option<Vec<String>>,
    /// The command whose help is asked for.
    pub(crate) help: Option<Vec<String>>,
    /// Whether the tools that the engine needs are asked for.
    pub(crate) prerequisites: Option<bool>,
}

/// What a request asks for, as far as it is told from the request alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Question {
    /// The caller's own name for it.
    pub id: String,
    /// The operation, which is one of the six.
    pub operation: String,
    /// Whether it may write.
    pub may_write: bool,
    /// The engine the caller means.
    pub engine: Option<String>,
    /// A folder of the project.
    pub project: Option<PathBuf>,
    /// The folder a new app's folder is made in.
    pub into: Option<PathBuf>,
    /// The new app's name.
    pub name: Option<String>,
    /// The release, by its whole commit.
    pub release: Option<String>,
    /// The checkout of the starter.
    pub starter: Option<PathBuf>,
}

impl Question {
    /// Reads the request `bytes`. Nothing is looked at, and nothing is started.
    ///
    /// # Errors
    ///
    /// What is wrong in the request itself, `unknown-operation` among it.
    pub fn of(bytes: &[u8]) -> Result<Self, Fault> {
        let (its, _) = Request::read(bytes)?;
        let arguments = its.arguments.as_deref().unwrap_or_default();
        let is_preview = its.preview.unwrap_or_default();
        Ok(Self {
            may_write: operation::writes(&its.operation, arguments, is_preview),
            id: its.id,
            operation: its.operation,
            engine: its.engine,
            project: its.project,
            into: its.into,
            name: its.name,
            release: its.release,
            starter: its.starter,
        })
    }
}

/// The one field that is read before any other.
#[derive(Deserialize)]
struct Head {
    /// The document's kind and version.
    schema: String,
}

/// The refusal of a call that is wrong in itself.
pub(crate) fn usage(says: impl Into<String>) -> Fault {
    Refusal::new(Its::Usage, says).into()
}

/// The `id` and the `operation` of `bytes`, as far as they can be told, so that a refusal can be
/// matched to its request.
pub(crate) fn told(bytes: &[u8]) -> (Option<String>, Option<String>) {
    let value: Value = serde_json::from_slice(bytes).unwrap_or_default();
    let field = |name: &str| {
        let text = value.get(name)?.as_str()?;
        is_id(text).then(|| text.to_owned())
    };
    (field("id"), field("operation"))
}

/// Whether `text` can be an `id`.
fn is_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST && !text.contains(char::is_control)
}

/// `path` when it is a whole one, as the field `name` must be.
fn whole(name: &str, path: Option<&Path>) -> Result<(), Fault> {
    match path {
        Some(path) if !path.is_absolute() => Err(usage(format!(
            "`{name}` is not a whole path; the adapter has no folder of its own to start from"
        ))),
        _ => Ok(()),
    }
}

impl Request {
    /// Reads `bytes`.
    ///
    /// # Errors
    ///
    /// `malformed`, `unknown-schema`, `unknown-operation`, and `usage` for a field the operation
    /// does not take, one it needs, and two that say different things.
    pub(crate) fn read(bytes: &[u8]) -> Result<(Self, Operation), Fault> {
        let malformed = |why: String| Fault::from(Refusal::new(Its::Malformed, why));
        if u64::try_from(bytes.len()).is_ok_and(|length| length > MOST) {
            return Err(malformed(format!(
                "the request has more than {MOST} bytes; send a shorter one"
            )));
        }
        // By itself serde takes a list of the values for an object too.
        if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
            return Err(malformed(
                "the request is no JSON object; send one, as `PROTOCOL.md` has it".to_owned(),
            ));
        }
        let unread = |error: serde_json::Error| {
            malformed(format!(
                "the request cannot be read: {error}; send one JSON object"
            ))
        };
        let head: Head = serde_json::from_slice(bytes).map_err(unread)?;
        if head.schema != SCHEMA {
            return Err(Refusal::new(
                Its::UnknownSchema,
                format!(
                    "the request is `{}`, and this adapter knows `{SCHEMA}` alone",
                    head.schema.escape_debug()
                ),
            )
            .into());
        }
        let request: Self = serde_json::from_slice(bytes).map_err(unread)?;
        if !is_id(&request.id) {
            return Err(malformed(format!(
                "`id` has 1 to {LONGEST} bytes and no control character"
            )));
        }
        let asked = OPERATIONS
            .iter()
            .find(|(name, ..)| *name == request.operation);
        let Some((name, operation, takes, needs)) = asked else {
            let names: Vec<&str> = operations().collect();
            return Err(Fault::new(
                Word::UnknownOperation,
                format!(
                    "`{}` is none of `{}`",
                    request.operation.escape_debug(),
                    names.join("`, `")
                ),
            ));
        };
        request.fits(name, takes, needs)?;
        Ok((request, *operation))
    }

    /// Holds the fields to what the operation `name` `takes` and `needs`.
    fn fits(&self, name: &str, takes: &[&str], needs: &[&str]) -> Result<(), Fault> {
        let given = [
            ("engine", self.engine.is_some()),
            ("project", self.project.is_some()),
            ("into", self.into.is_some()),
            ("name", self.name.is_some()),
            ("release", self.release.is_some()),
            ("starter", self.starter.is_some()),
            ("offline", self.offline.is_some()),
            ("preview", self.preview.is_some()),
            ("arguments", self.arguments.is_some()),
            ("help", self.help.is_some()),
            ("prerequisites", self.prerequisites.is_some()),
        ];
        for (field, is_given) in given {
            if is_given && !takes.contains(&field) {
                return Err(usage(format!("`{name}` takes no `{field}`; leave it out")));
            }
            if !is_given && needs.contains(&field) {
                return Err(usage(format!("`{name}` needs `{field}`")));
            }
        }
        if self.project.is_some() && self.release.is_some() {
            return Err(usage(
                "`project` and `release` were both given, and a project has the release it is \
                 recorded with; leave one out",
            ));
        }
        whole("project", self.project.as_deref())?;
        whole("into", self.into.as_deref())?;
        whole("starter", self.starter.as_deref())?;
        let lists = [&self.arguments, &self.help];
        let mut words = lists.into_iter().flatten().flatten();
        if words.any(|word| word.contains('\0')) {
            return Err(usage(
                "an argument has a NUL, which no program can be given",
            ));
        }
        Ok(())
    }
}
