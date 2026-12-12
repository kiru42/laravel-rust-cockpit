//! The Brain view: home, tree, search and map, read only.

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::brain::SCOPES;
use crate::config::brain::Brain;

async fn library(brain: &Section<Brain>) -> laravel::Result<std::sync::Arc<crate::brain::Library>> {
    let brain = brain.open();
    Ok(tokio::task::spawn_blocking(move || brain.library()).await??)
}

/// « Par où commencer », the top folders and the brain's health.
pub async fn home(brain: Section<Brain>) -> laravel::Result<Page> {
    let library = library(&brain).await?;
    let tops: Vec<_> = library
        .tree()
        .folders
        .into_iter()
        .filter(|folder| !folder.hint.is_empty())
        .map(|folder| json!({ "path": folder.path, "label": folder.label, "hint": folder.hint, "count": folder.count }))
        .collect();
    Ok(inertia::render(
        "Brain/Home",
        props! {
            start => library.start(),
            tops,
            health => library.health(),
            counts => library.counts(),
        },
    ))
}

/// Every visible folder and note.
pub async fn tree(brain: Section<Brain>) -> laravel::Result<Page> {
    let library = library(&brain).await?;
    Ok(inertia::render("Brain/Tree", props! { tree => library.tree() }))
}

#[laravel::query]
pub struct SearchQuery {
    q: Option<String>,
    scope: Option<String>,
}

/// Finds notes by title or text, filtered by Livres, Sources, Projets, Domaines.
pub async fn search(Query(query): Query<SearchQuery>, brain: Section<Brain>) -> laravel::Result<Page> {
    let scope = query
        .scope
        .filter(|scope| SCOPES.contains(&scope.as_str()))
        .unwrap_or_else(|| "all".to_owned());
    let q: String = query.q.unwrap_or_default().chars().take(200).collect();
    let library = library(&brain).await?;
    Ok(inertia::render(
        "Brain/Search",
        props! {
            hits => library.search(&q, &scope, 60),
            counts => library.counts(),
            q,
            scope,
        },
    ))
}

#[laravel::query]
pub struct MapQuery {
    private: Option<String>,
}

/// Draws the notes and their links; `?private=hide` leaves the private parts off.
pub async fn map(Query(query): Query<MapQuery>, brain: Section<Brain>) -> laravel::Result<Page> {
    let hide = query.private.as_deref() == Some("hide");
    let can_show = brain.show_private;
    let library = library(&brain).await?;
    Ok(inertia::render(
        "Brain/Map",
        props! {
            map => library.map(hide),
            "hidePrivate" => hide,
            "canShow" => can_show,
        },
    ))
}
