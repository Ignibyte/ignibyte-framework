//! The `TellOverdue` job. This file is the app's: `ignibyte make:job` wrote it once.

use std::collections::BTreeMap;

use laravel::notification;
use laravel::queue::{Queueable, job};
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Task, TaskStatus, User};
use crate::notifications::DueReminder;

/// Tells each user, in the night after a day ends in London, which of their tasks were due by it.
#[derive(Queueable)]
pub struct TellOverdue {
    /// The moment it runs for, which its schedule was due at: daily at 01:30 Europe/London.
    pub moment: Timestamp,
}

#[job(name = "tell_overdue")]
impl TellOverdue {
    async fn handle(self) -> laravel::Result<()> {
        // The day that ended is London's, the one before the moment's there.
        let day = self.moment.in_tz("Europe/London")?.date().checked_sub(1.day())?;
        let overdue = Task::query()
            .filter(Task::status.ne(TaskStatus::Done))
            .filter(Task::done.eq(false))
            .filter(Task::due.le(day))
            .order_by(Task::due)
            .order_by(Task::id)
            .get()
            .await?;
        let mut owed: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for task in overdue {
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
