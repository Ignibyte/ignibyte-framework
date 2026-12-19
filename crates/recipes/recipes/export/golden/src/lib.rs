mod app;
pub mod config;
mod console;
pub mod crud;
pub mod dashboards;
pub mod events;
pub mod exports;
pub mod forms;
pub mod http;
pub mod inbox;
pub mod listeners;
pub mod lists;
pub mod models;
pub mod notifications;
pub mod page;
pub mod roles;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod testing;

pub use app::{configure, create};
