//! « Favoris »: the links of Bookmarks.md, pinned first, then by folder; add, move, pin, archive, delete, one commit
//! each, with « Annuler ».

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::brain::{self, Bookmark, BookmarkOp};
use crate::config::brain::Brain;
use crate::http::handlers::writes;

#[derive(Serialize)]
struct Group {
    path: Vec<String>,
    items: Vec<Bookmark>,
}

/// The pinned links, then every folder with its own links (folders with none included, to move into).
pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let brain = brain.open();
    let bookmarks = tokio::task::spawn_blocking(move || brain.bookmarks()).await??;
    let mut groups: Vec<Group> = Vec::new();
    let group = |groups: &mut Vec<Group>, path: &[String]| match groups.iter().position(|g| g.path == path) {
        Some(i) => i,
        None => {
            groups.push(Group {
                path: path.to_vec(),
                items: Vec::new(),
            });
            groups.len() - 1
        }
    };
    if bookmarks.items.iter().any(|item| item.folder.is_empty()) {
        group(&mut groups, &[]);
    }
    for folder in &bookmarks.folders {
        group(&mut groups, &folder.path);
    }
    let mut pinned = Vec::new();
    for item in bookmarks.items {
        if item.pin {
            pinned.push(item.clone());
        }
        let i = group(&mut groups, &item.folder);
        groups[i].items.push(item);
    }
    Ok(inertia::render("Bookmarks/Index", props! { pinned, groups }))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreBookmark {
    #[validate(required, one_of("add", "move", "pin", "archive", "delete"))]
    action: String,
    #[validate(max_length(2048))]
    url: Option<String>,
    #[validate(max_length(300))]
    title: Option<String>,
    /// The folder's names joined by a line break.
    #[validate(max_length(600))]
    folder: Option<String>,
    #[serde(default)]
    n: usize,
    #[validate(max_length(2048))]
    item: Option<String>,
}

/// Applies one change to Bookmarks.md.
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreBookmark>) -> laravel::Result<Redirect> {
    let folder = form.folder.unwrap_or_default();
    let op = BookmarkOp {
        action: form.action,
        url: form.url.unwrap_or_default(),
        title: form.title.unwrap_or_default(),
        folder: if folder.trim().is_empty() {
            Vec::new()
        } else {
            folder.split('\n').map(str::to_owned).collect()
        },
        n: form.n,
        item: form.item.unwrap_or_default(),
    };
    let what = match (op.title.is_empty(), op.action.as_str()) {
        (false, _) => op.title.clone(),
        (true, "add") => brain::site(&brain::link_href(&op.url)),
        (true, _) => brain::site(&op.item),
    };
    let outcome = writes::run(&brain, move |brain| Ok(brain.change_bookmark(&op))).await??;
    writes::done(outcome, &format!("Favoris mis à jour : {what}"))
}
