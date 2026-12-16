//! What the `YourTasks` block shows. This file is the app's: `ignibyte
//! make:block` wrote it once and never rewrites it. Where the block stands
//! and who sees it are in `blocks/your_tasks.block.toml`.

use serde::Serialize;

use crate::blocks::At;
use crate::models::{Task, TaskStatus, User};

/// The most tasks it lists.
const MOST: u64 = 5;

/// What the block shows: the props of its component.
#[derive(Serialize)]
pub struct Shown {
    /// The tasks, the soonest due first.
    pub tasks: Vec<Due>,
}

/// One task.
#[derive(Serialize)]
pub struct Due {
    /// Its id, which its page is at.
    pub id: u64,
    /// What it is.
    pub title: String,
}

/// The tasks of `user` that are not done; `None` when there is none.
///
/// # Errors
///
/// When they cannot be read. The page is then drawn without the block.
pub async fn read(user: &User, _at: &At) -> laravel::Result<Option<Shown>> {
    let tasks = Task::query()
        .filter(Task::owner_id.eq(user.id) & Task::status.ne(TaskStatus::Done))
        .order_by(Task::due.asc())
        .order_by(Task::id.asc())
        .limit(MOST)
        .get()
        .await?;
    let tasks: Vec<Due> = tasks
        .into_iter()
        .map(|task| Due {
            id: task.id,
            title: task.title,
        })
        .collect();

    Ok((!tasks.is_empty()).then_some(Shown { tasks }))
}
