mod app;
pub mod blocks;
pub mod config;
mod console;
pub mod crud;
pub mod dashboards;
pub mod events;
pub mod forms;
pub mod http;
pub mod listeners;
pub mod lists;
pub mod live;
pub mod models;
pub mod page;
pub mod roles;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod testing;

pub use app::{configure, create};
