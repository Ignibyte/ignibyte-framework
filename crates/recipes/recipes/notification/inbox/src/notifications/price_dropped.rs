//! The `PriceDropped` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::notification;

use crate::inbox::{Inbox, Notice};
use crate::models::User;

/// A vehicle's price went down.
pub struct PriceDropped {}

#[notification]
impl PriceDropped {
    #[via(Inbox)]
    fn app(&self, _user: &User) -> Notice {
        Notice::new("Price dropped")
    }
}
