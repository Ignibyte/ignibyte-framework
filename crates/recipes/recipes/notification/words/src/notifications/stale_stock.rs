//! The `StaleStock` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::mail::Mailable;
use laravel::notification;

use crate::inbox::{Inbox, Notice};
use crate::models::User;

/// A vehicle that has not sold in a month.
pub struct StaleStock {}

#[notification]
impl StaleStock {
    fn mail(&self, user: &User) -> impl Mailable {
        StaleStockMail {
            name: user.name.clone(),
        }
    }

    #[via(Inbox)]
    fn app(&self, _user: &User) -> Notice {
        Notice::new("Stale stock")
    }
}

/// The mail, whose fields its view reads.
#[derive(Mailable)]
#[mail(subject = "Stale stock", view = "mail.stale-stock")]
pub struct StaleStockMail {
    pub name: String,
}
