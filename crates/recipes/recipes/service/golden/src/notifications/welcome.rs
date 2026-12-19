//! The `Welcome` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::mail::Mailable;
use laravel::notification;

use super::Recipient;

/// Thanks someone with no account for writing.
pub struct Welcome {}

#[notification]
impl Welcome {
    fn mail(&self, to: &Recipient) -> impl Mailable {
        WelcomeMail { name: to.name.clone() }
    }
}

/// The mail, whose fields its view reads.
#[derive(Mailable)]
#[mail(subject = "Welcome", view = "mail.welcome")]
pub struct WelcomeMail {
    pub name: String,
}
