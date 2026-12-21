//! The `DueReminder` notification. This file is the app's: `ignibyte make:notification` wrote it once.

use laravel::mail::Mailable;
use laravel::notification;

use crate::inbox::{Inbox, Notice};
use crate::models::User;

/// The tasks a user has due by a day, not yet done.
pub struct DueReminder {
    /// The day, as `2026-12-01`.
    pub day: String,
    /// The tasks' titles, the soonest due first.
    pub titles: Vec<String>,
}

#[notification]
impl DueReminder {
    fn mail(&self, user: &User) -> impl Mailable {
        DueReminderMail {
            name: user.name.clone(),
            day: self.day.clone(),
            titles: self.titles.clone(),
        }
    }

    #[via(Inbox)]
    fn app(&self, _user: &User) -> Notice {
        let count = self.titles.len();
        let tasks = if count == 1 { "task" } else { "tasks" };
        Notice::new(format!("{count} {tasks} due by {}", self.day))
            .saying(self.titles.join("\n"))
            .leading_to("/tasks")
    }
}

/// The mail, whose fields its view reads.
#[derive(Mailable)]
#[mail(subject = "Tasks due", view = "mail.due-reminder")]
pub struct DueReminderMail {
    pub name: String,
    pub day: String,
    pub titles: Vec<String>,
}
