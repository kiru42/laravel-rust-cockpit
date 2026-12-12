use laravel::config::Section;
use laravel::inertia::{self, Page, props};

use crate::config::brain::Brain;

/// « Listes »: every never-ending list of the brain.
pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let brain = brain.open();
    let lists = tokio::task::spawn_blocking(move || brain.lists()).await??;
    Ok(inertia::render("Lists/Index", props! { lists }))
}
