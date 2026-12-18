//! The `SendReminders` job. This file is the app's: `ignibyte make:job` wrote it once.

use std::collections::BTreeMap;

use laravel::notification;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

use crate::models::{Task, TaskStatus, User};
use crate::notifications::DueReminder;

/// Reminds each user of their tasks due by the day it runs for.
#[derive(Queueable)]
pub struct SendReminders {
    /// The moment it runs for, which its schedule was due at: daily at 07:00.
    pub moment: Timestamp,
}

#[job(name = "send_reminders")]
impl SendReminders {
    async fn handle(self) -> laravel::Result<()> {
        // The day is the moment's, so a run by hand for another day judges by it.
        let day = self.moment.to_zoned_datetime(TimeZone::UTC).date();
        let due = Task::query()
            .filter(Task::status.ne(TaskStatus::Done))
            .filter(Task::done.eq(false))
            .filter(Task::due.le(day))
            .order_by(Task::due)
            .order_by(Task::id)
            .get()
            .await?;
        let mut owed: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for task in due {
            owed.entry(task.owner_id).or_default().push(task.title);
        }
        let owners: Vec<u64> = owed.keys().copied().collect();
        let users = User::query().filter(User::id.is_in(owners)).get().await?;
        for user in users {
            let titles = owed.remove(&user.id).unwrap_or_default();
            let reminder = DueReminder {
                day: day.to_string(),
                titles,
            };
            notification::to(&user).queue(reminder).await?;
        }

        Ok(())
    }
}
