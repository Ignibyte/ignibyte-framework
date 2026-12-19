//! The `LoanCalculator` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/loan_calculator.page.toml`.

use laravel::prelude::*;
use serde::Serialize;

use crate::calculators::loan_payment::{Defaults, Given, Shown};
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct LoanCalculatorPage {
    /// The loan, worked out from what the form's query gives.
    calculator: Shown,
}

impl Page for LoanCalculatorPage {
    const VIEW: &'static str = "pages.loan-calculator";
}

/// The page, with the payment of the loan the query asks about.
pub async fn show(Query(given): Query<Given>) -> Drawn {
    page(LoanCalculatorPage {
        calculator: given.shown(Defaults::default()),
    })
}
