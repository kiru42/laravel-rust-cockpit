use laravel::config::Section;
use laravel::inertia::{self, Page, props};

use crate::config::brain::Brain;

pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let brain = brain.open();
    let folders = tokio::task::spawn_blocking(move || brain.folders()).await??;
    let (areas, projects): (Vec<_>, Vec<_>) = folders.into_iter().partition(|folder| folder.kind == "area");

    Ok(inertia::render("Folders/Index", props! { areas, projects }))
}
