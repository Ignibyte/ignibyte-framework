//! The `Loan` crud's handlers. This file is the module's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::loan` is generated from `modules/library/entities/loan.entity.toml`.

use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::crud::loan::{self, Create, Edit, Saved, Search};
use crate::provider::Owner;

/// The list of the user's rows.
pub async fn index(user: Owner, Query(search): Query<Search>) -> laravel::Result<Page> {
    Ok(inertia::render("loans/Index", loan::index(&user, &search).await?))
}

/// One row.
pub async fn show(user: Owner, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("loans/Show", loan::show(&user, id).await?))
}

/// The form for a new row.
pub async fn create(user: Owner) -> laravel::Result<Page> {
    Ok(inertia::render("loans/Create", loan::blank(&user).await?))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Owner, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = loan::store(&user, input).await?;

    Ok(Redirect::to(loan::path(&row)))
}

/// The form for a row the user has.
pub async fn edit(user: Owner, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("loans/Edit", loan::edit(&user, id).await?))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(user: Owner, Params(id): Params<u64>, Valid(input): Valid<Edit>) -> laravel::Result<Response> {
    Ok(match loan::save(&user, id, input).await? {
        Saved::Written(row) => Redirect::to(loan::path(&row)).into_response(),
        Saved::Stale(props) => inertia::render("loans/Edit", props).with_status(409).into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Owner, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    loan::delete(&user, id).await?;

    Ok(Redirect::to("/loans"))
}
