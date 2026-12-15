//! The starter's own model and factory pass; a second model in the
//! starter's file does not.

use laravel::prelude::*;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
}

#[factory(User)]
pub struct UserFactory;

#[model(table = "invoices")] // caught: extra
pub struct Invoice {
    pub id: u64,
}
