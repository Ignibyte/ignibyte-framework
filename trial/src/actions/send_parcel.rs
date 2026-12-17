//! The action `SendParcel`: A parcel goes out. This file is the app's: `ignibyte
//! make:action` wrote it once and never rewrites it. Its form, its routes and the
//! transaction it runs in are generated from `actions/send_parcel.action.toml`.

use laravel::model::update;

use crate::actions::half::send_parcel::{Input, Rows};
use crate::models::{ParcelState, User};

/// Marks the parcel as sent, and when, and goes back to it.
pub async fn run(_user: &User, rows: Rows, _input: &Input) -> laravel::Result<String> {
    let mut parcel = rows.parcel;
    update!(parcel {
        state: ParcelState::Sent,
        sent_at: Some(laravel::now()),
    })
    .await?;

    Ok(format!("/parcels/{}", parcel.id))
}
