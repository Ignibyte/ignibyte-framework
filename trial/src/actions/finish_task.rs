//! The action `FinishTask`: A task is done, and a note says how it went. This file is
//! the app's: `ignibyte make:action` wrote it once and never rewrites it. Its form,
//! its routes and the transaction it runs in are generated from
//! `actions/finish_task.action.toml`.

use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::half::finish_task::{Input, Rows};
use crate::models::{Note, TaskStatus, User};

/// Writes the note, then finishes the task, and goes to the task. A task that took
/// less time than none is refused, and the note with it.
pub async fn run(user: &User, rows: Rows, input: &Input) -> laravel::Result<String> {
    let mut task = rows.task;
    let sent = rows
        .parcel
        .map(|parcel| format!("\nWith the parcel {}.", parcel.number));
    create!(Note {
        owner: user,
        title: format!("Done: {}", task.title),
        body: format!("{}{}", input.how, sent.unwrap_or_default()),
    })
    .await?;
    if input.minutes < 0 {
        invalid!(minutes => "It took some time.");
    }
    update!(task {
        status: TaskStatus::Done,
        done: true,
        estimate: Some(input.minutes),
    })
    .await?;

    Ok(format!("/tasks/{}", task.id))
}
