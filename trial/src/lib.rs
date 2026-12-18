pub mod actions;
mod app;
pub mod blocks;
pub mod checks;
pub mod config;
mod console;
pub mod crud;
pub mod dashboards;
pub mod events;
pub mod feeds;
pub mod forms;
pub mod http;
pub mod jobs;
pub mod listeners;
pub mod lists;
pub mod members;
pub mod models;
pub mod modules;
pub mod notifications;
pub mod page;
pub mod roles;
pub mod routes;
pub mod rows;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod services;
pub mod testing;

pub use app::{configure, create};
