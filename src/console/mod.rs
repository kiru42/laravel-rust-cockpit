mod inspire;
pub mod recap;

use laravel::schedule::{self, Schedule};

/// The scheduler counts in UTC: 21:00 in Paris is 20:00 UTC in winter, 19:00 in summer.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .command("notify:recap")
        .twice_daily(19, 20)
        .when(async || -> laravel::Result<bool> { Ok(recap::at_paris(21)) });
}
