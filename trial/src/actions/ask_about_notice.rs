//! The action `AskAboutNotice`: A visitor asks about a notice, and is mailed a
//! thank-you. This file is the app's: `ignibyte make:action` wrote it once and never
//! rewrites it. Its form, its routes and the transaction it runs in are generated
//! from `actions/ask_about_notice.action.toml`.

use laravel::model::create;
use laravel::notification;

use crate::actions::half::ask_about_notice::{Input, Rows};
use crate::models::Inquiry;
use crate::notifications::{Recipient, Thanks};

/// Keeps the question, queues the visitor's thank-you, and goes back to the notice.
pub async fn run(rows: Rows, input: &Input) -> laravel::Result<String> {
    let notice = rows.announcement;
    create!(Inquiry {
        name: input.name.clone(),
        email: input.email.clone(),
        question: input.question.clone(),
        call_at: input.call_at,
        announcement: &notice,
    })
    .await?;
    let visitor = Recipient {
        name: input.name.clone(),
        email: input.email.clone(),
    };
    notification::to(&visitor)
        .queue(Thanks {
            title: notice.title.clone(),
        })
        .await?;

    Ok(format!("/notices/{}", notice.id))
}
