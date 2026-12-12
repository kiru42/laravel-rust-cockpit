//! « Revue »: the backlog to sort out and the brain lines to fix.

use laravel::config::Section;
use laravel::inertia::{self, Page, props};

use crate::brain;
use crate::config::brain::Brain;

pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let today = brain::today(laravel::now().timestamp());
    let brain = brain.open();
    let review = tokio::task::spawn_blocking(move || brain.review(today)).await??;
    Ok(inertia::render(
        "Review/Index",
        props! { triage => review.triage, issues => review.issues },
    ))
}
