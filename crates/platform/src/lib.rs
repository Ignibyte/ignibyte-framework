//! One `ignibyte` for every engine. A new project is made by the engine that is asked for, and a
//! project that is there is worked on by the exact release it is recorded with, or not at all.
//! `README.md` beside it says each word and each file.

mod ask;
mod choices;
mod doctor;
mod engines;
mod fault;
mod home;
mod paths;
mod said;
mod settings;
mod setup;
mod work;

pub use choices::Browser;
pub use doctor::Finding;
pub use doctor::doctor;
pub use fault::Fault;
pub use fault::Word;
pub use home::Home;
pub use said::Told;
pub use settings::Choice;
pub use settings::configure;
pub use settings::shell;
pub use setup::Given;
pub use setup::install;
pub use work::New;
pub use work::Task;
pub use work::hook;
pub use work::make;
pub use work::pass;
pub use work::relock;
pub use work::work;
