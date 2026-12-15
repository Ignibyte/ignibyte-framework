mod inspire;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}

// @generated:begin ignibyte commands
mod user_create;
// @generated:end

// @generated:begin ignibyte own-commands
mod send_digests;
// @generated:end
