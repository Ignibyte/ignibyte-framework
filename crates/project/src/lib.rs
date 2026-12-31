//! Which engine made a project, by which exact release and tools, and on which lock.
//!
//! `CONTRACT.md` is the contract, for a reader in any language. This crate reads a project,
//! records one and takes a changed lock, or refuses with one [`Word`] and leaves the project
//! as it was. It runs nothing, and takes no program's place from a project.

mod document;
mod lock;
mod marks;
mod profile;
mod project;
mod provider;
mod reading;
mod recording;
mod refusal;
mod safe;
mod write;

pub use document::objects;
pub use lock::Format;
pub use lock::Package;
pub use marks::Mark;
pub use profile::Release;
pub use profile::provider;
pub use project::Named;
pub use project::Pinned;
pub use project::Project;
pub use project::Recorded;
pub use provider::Build;
pub use provider::Known;
pub use provider::Lock;
pub use provider::Place;
pub use provider::Provider;
pub use provider::Tool;
pub use reading::Asked;
pub use reading::Evidence;
pub use reading::Pair;
pub use reading::Reading;
pub use reading::Seen;
pub use reading::Used;
pub use reading::host;
pub use reading::read;
pub use reading::recorded;
pub use reading::unrecorded;
pub use recording::record;
pub use recording::relock;
pub use refusal::Refusal;
pub use refusal::Word;
pub use safe::bytes;
pub use safe::is_hex;
pub use safe::sha256;
pub use safe::sha256_of;
pub use safe::within;
pub use write::place;
pub use write::publish;
