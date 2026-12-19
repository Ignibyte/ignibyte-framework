//! The `Thanks` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::mail::Mailable;
use laravel::notification;

use super::Recipient;

/// A visitor is thanked for the question they asked.
pub struct Thanks {
    /// The title of the notice they asked about.
    pub title: String,
}

#[notification]
impl Thanks {
    fn mail(&self, to: &Recipient) -> impl Mailable {
        ThanksMail {
            name: to.name.clone(),
            title: self.title.clone(),
        }
    }
}

/// The mail, whose fields its view reads.
#[derive(Mailable)]
#[mail(subject = "Thank you for your question", view = "mail.thanks")]
pub struct ThanksMail {
    pub name: String,
    pub title: String,
}
