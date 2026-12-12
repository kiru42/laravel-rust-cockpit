use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::brain::Error;
use crate::config::brain::Brain;

#[laravel::query]
pub struct NoteQuery {
    #[validate(max_length(1024))]
    path: String,
}

pub async fn show(Query(query): Query<NoteQuery>, brain: Section<Brain>) -> laravel::Result<Page> {
    let brain = brain.open();
    let note = match tokio::task::spawn_blocking(move || brain.note(&query.path)).await? {
        Ok(note) => note,
        Err(Error::NotFound | Error::Invalid) => laravel::abort!(404),
        Err(error) => return Err(error.into()),
    };
    let segments: Vec<&str> = note.path.split('/').collect();
    let crumbs: Vec<_> = segments[..segments.len() - 1]
        .iter()
        .map(|label| json!({ "label": label }))
        .collect();

    Ok(inertia::render(
        "Notes/Show",
        props! {
            path => note.path,
            title => note.title,
            html => note.html,
            crumbs,
        },
    ))
}
