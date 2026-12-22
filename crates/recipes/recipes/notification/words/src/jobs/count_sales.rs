//! The `CountSales` job. This file is the app's: `ignibyte make:job` wrote it once.

use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

/// Counts the day's sales as the lot closes.
#[derive(Queueable)]
pub struct CountSales {
    /// The moment it runs for, which its schedule was due at: daily at 18:00 America/Chicago.
    pub moment: Timestamp,
}

#[job(name = "count_sales")]
impl CountSales {
    async fn handle(self) -> laravel::Result<()> {
        Ok(())
    }
}
