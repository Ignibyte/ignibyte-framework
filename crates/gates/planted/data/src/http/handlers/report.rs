//! An app's handler that reaches what is not its own.

use billing::models::Invoice; // caught: foreign
use billing::{Provider, models}; // caught: foreign
use billing::*; // caught: foreign
use billing as money; // caught: foreign
use laravel::db;
use laravel::db::{Transaction, table}; // caught: raw
use laravel::db::*; // caught: raw
use laravel::db as store; // caught: raw
use laravel::{db as tables, queue}; // caught: raw

/// What a module makes public is there to be called.
pub async fn fine() {
    billing::crud::invoices::routes();
    crate::models::User::query().await;
}

/// SQL by its text, in each of its forms.
pub async fn raw(id: u64) {
    db::query!("SELECT * FROM invoices WHERE id = {id}").await; // caught: raw
    laravel::db::table("invoices").count().await; // caught: raw
    db::connection("archive").table("invoices").await; // caught: raw
    vec![db::raw!("now()")]; // caught: raw
    let mut held = db::begin().await; // caught: raw
    db::manager().connection_names(); // caught: raw
    db::transaction(async |tx| {
        tx.query("DELETE FROM invoices").statement().await; // caught: raw
        tx.query(r#"select 1"#).statement().await; // caught: raw
        crate::models::User::query().await
    })
    .await;
}

/// A cast of a number named as a module, and a search that holds no SQL.
pub fn cast(stock: u32, request: &Request) -> u64 {
    request.query("with_trashed");
    stock as u64
}
