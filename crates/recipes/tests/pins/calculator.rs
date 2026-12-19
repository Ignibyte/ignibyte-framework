//! The `calculator` recipe: its golden, and what it refuses.

use std::path::PathBuf;

use crate::support;

/// The golden: the shell's, with a calculator of a loan's payment.
fn golden() -> PathBuf {
    support::folder("recipes/calculator/golden")
}

/// What a loan costs a month, and a sentence for a price the down payment and
/// the trade-in cover.
const LOAN: &[&str] = &[
    "make:calculator",
    "LoanPayment",
    "--about",
    "What a loan costs a month.",
    "--input",
    "price:money=20000",
    "--input",
    "down:money=2000",
    "--input",
    "trade_in:money",
    "--input",
    "rate:percent=6.9",
    "--input",
    "months:number=60",
    "--output",
    "principal:money = max(price - down - trade_in, 0)",
    "--output",
    "payment:money = if principal = 0 then 0 else if rate = 0 then principal / months \
     else principal * (rate / 1200) / (1 - pow(1 + rate / 1200, -months))",
    "--output",
    "share:percent = round(-(-down) / price * 1000) / 10",
    "--says",
    "down + trade_in >= price and not (price = 0) => The down payment and the trade-in cover \
     the price.",
];

#[test]
fn the_calculator_recipe_matches_its_golden() -> Result<(), String> {
    let app = support::scratch(
        "calculator-golden",
        &support::folder("recipes/shell/golden"),
    )?;
    support::done(&app, LOAN)?;
    support::done(&app, &["regenerate", "--check"])?;
    support::hold(&golden(), &app)
}

/// `make:calculator Other` with the input `price`, and `more`.
fn other(more: &[&'static str]) -> Vec<&'static str> {
    let mut out = vec![
        "make:calculator",
        "Other",
        "--about",
        "x",
        "--input",
        "price:money",
    ];
    out.extend(more);
    out
}

/// Each refusal: what is given after the input `price`, and what is said.
const REFUSALS: [(&[&str], &str); 12] = [
    (
        &["--output", "x:money = 1 +"],
        "the formula of `x`: a number is wanted at the end",
    ),
    (
        &["--output", "x:money = price + nothing"],
        "`nothing` is no input, nor an output before it; it may read price",
    ),
    (
        &["--output", "x:money = y", "--output", "y:money = 1"],
        "`y` is no input, nor an output before it",
    ),
    (&["--output", "price:money = 1"], "`price` is named twice"),
    (
        &["--output", "x:euro = price"],
        "`x` is `euro`, and a number here is money, number, percent",
    ),
    (
        &["--output", "x:money = price", "--says", "price => Hi."],
        "it is a number, where a comparison is wanted",
    ),
    (
        &["--output", "x:money = price > 1"],
        "the formula of `x`: it is a comparison, where a number is wanted",
    ),
    (
        &["--output", "if:money = price"],
        "`if` is a word the formula or its Rust keeps",
    ),
    (
        &["--output", "x:money = pow(price)"],
        "`pow` takes 2, and is given 1",
    ),
    (
        &["--output", "x:money = price * 1234567890123456"],
        "has more digits than a number here holds, 15",
    ),
    (
        &["--output", "x:money = price ^ 2"],
        "`^` is not in what a formula may say",
    ),
    (&[], "a calculator has an input and an output at least"),
];

#[test]
fn a_calculator_that_cannot_be_worked_out_is_refused() -> Result<(), String> {
    let app = support::scratch("calculator-refused", &golden())?;
    for (more, wanted) in REFUSALS {
        support::refused(&app, &other(more), &[wanted])?;
    }
    support::refused(&app, LOAN, &["calculators/loan_payment.calculator.toml"])
}
