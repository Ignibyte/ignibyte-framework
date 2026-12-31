//! The recipe engine behind `ignibyte`, the command an agent builds a
//! Laravel Rust app through.
//!
//! Each capability an app has is made by a recipe, `ignibyte make:<id>`,
//! and brought up to date by `ignibyte regenerate`; the agent edits only
//! the seams a recipe leaves (CONSTITUTION §20). A recipe is a folder under
//! `recipes/`, embedded in the binary: its `recipe.toml`, its templates and,
//! for the pins, its golden output.

mod action;
mod app;
pub mod audit;
mod block;
mod calculator;
mod catalog;
mod check;
mod cli;
#[path = "../recipes/shell/templates/page_clock.rs"]
mod clock;
mod compose;
mod crud;
mod dashboard;
mod engine;
mod entity;
mod error;
mod explain;
mod export;
mod feed;
mod find;
mod form;
mod frame;
mod framework;
mod guide;
mod handwritten;
mod helpers;
mod icons;
mod inbox;
mod knowledge;
mod library;
mod likeness;
mod list;
mod live;
mod look;
mod members;
mod module;
mod outputs;
mod page;
mod part;
mod product;
mod proof;
mod questions;
mod record;
mod remove;
mod render;
mod role;
mod row;
mod rules;
mod scenarios;
mod schedule;
mod schema;
mod seed;
mod shell;
mod specs;
mod surface;
mod tool;
mod trace;
mod vibe;
mod wiki;
mod words;
mod workflow;
mod written;

pub use catalog::Kind;
pub use catalog::Maker;
pub use catalog::makers;
pub use catalog::problems;
pub use cli::run;
pub use engine::Mode;
pub use error::Error;
pub use written::FOLDERS;
pub use written::MODULE;
pub use written::Written;
pub use written::written;
