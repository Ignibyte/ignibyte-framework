//! The `Digest` service. This file is the app's: `ignibyte make:service` wrote it once.

use laravel::container::singleton;

use crate::models::{Task, TaskStatus, User};

/// Finds what a user has left to do.
pub struct Digest {
    /// The most tasks one digest names.
    limit: u64,
}

impl Digest {
    /// The users with an open task, by id.
    pub async fn users(&self) -> laravel::Result<Vec<User>> {
        let owners = Task::query()
            .filter(Task::status.ne(TaskStatus::Done))
            .filter(Task::done.eq(false))
            .distinct()
            .pluck(Task::owner_id)
            .await?;

        User::query()
            .filter(User::id.is_in(owners))
            .order_by(User::id)
            .get()
            .await
    }

    /// The titles of `user`'s open tasks, the oldest first.
    pub async fn titles(&self, user: &User) -> laravel::Result<Vec<String>> {
        Task::query()
            .filter(Task::owner_id.eq(user.id))
            .filter(Task::status.ne(TaskStatus::Done))
            .filter(Task::done.eq(false))
            .order_by(Task::id)
            .limit(self.limit)
            .pluck(Task::title)
            .await
    }
}

/// Builds the service, the first time something asks for `Inject<Digest>`.
#[singleton]
async fn digest() -> laravel::Result<Digest> {
    Ok(Digest { limit: 20 })
}
