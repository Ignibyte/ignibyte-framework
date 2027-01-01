//! One request in, one answer out: a project of the Rust engine found, made, grown, built,
//! checked or worked, by the programs of the exact release it is recorded with.
//!
//! `PROTOCOL.md` is the protocol. What is refused is said in one word, and every answer says
//! which programs were started and whether anything may have been written.

mod fault;
mod operation;
mod report;
mod request;
mod run;
mod serve;
mod site;
mod surroundings;
mod tree;

pub use fault::Fault;
pub use fault::Word;
pub use operation::answer;
pub use operation::refused;
pub use operation::writes;
pub use report::Diagnostic;
pub use report::Effect;
pub use report::Identity;
pub use report::Reason;
pub use report::Response;
pub use report::Said;
pub use report::Started;
pub use request::MOST;
pub use request::Question;
pub use serve::given;
pub use serve::serve;
pub use serve::tell;
pub use site::ENGINE;
pub use surroundings::HANDED;
pub use surroundings::find;
pub use tree::own_files;
