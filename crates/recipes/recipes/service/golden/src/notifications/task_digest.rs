//! The `TaskDigest` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::mail::Mailable;
use laravel::notification;

use crate::models::User;

/// What a user has left to do.
pub struct TaskDigest {}

#[notification]
impl TaskDigest {
    fn mail(&self, user: &User) -> impl Mailable {
        TaskDigestMail {
            name: user.name.clone(),
        }
    }
}

/// The mail, whose fields its view reads.
#[derive(Mailable)]
#[mail(subject = "Task digest", view = "mail.task-digest")]
pub struct TaskDigestMail {
    pub name: String,
}
