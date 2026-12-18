//! The `SweepStock` job. This file is the app's: `ignibyte make:job` wrote it once.

use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

/// Tells each Monday which vehicles have not sold in a month.
#[derive(Queueable)]
pub struct SweepStock {
    /// The moment it runs for, which its schedule was due at: weekly on Monday at 08:30.
    pub moment: Timestamp,
}

#[job(name = "sweep_stock")]
impl SweepStock {
    async fn handle(self) -> laravel::Result<()> {
        Ok(())
    }
}
