//! The `Alert` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::notification;

use crate::inbox::{Inbox, Notice};
use crate::models::User;

/// Something an admin should look at.
pub struct Alert {}

#[notification]
impl Alert {
    #[via(Inbox)]
    fn app(&self, _user: &User) -> Notice {
        Notice::new("Alert")
    }
}
