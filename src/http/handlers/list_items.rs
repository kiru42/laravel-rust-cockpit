use laravel::config::Section;
use laravel::prelude::*;

use crate::brain::{self, ListOp};
use crate::config::brain::Brain;
use crate::http::handlers::writes;

#[laravel::input]
#[validate(anyone)]
pub struct StoreListItem {
    #[validate(required, max_length(512))]
    file: String,
    #[validate(required, one_of("add", "toggle", "move"))]
    action: String,
    #[validate(max_length(200))]
    text: Option<String>,
    #[serde(default)]
    n: usize,
    #[serde(default)]
    to: usize,
    #[validate(max_length(400))]
    item: Option<String>,
}

/// Adds, ticks or moves a list item, one commit, with « Annuler ».
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreListItem>) -> laravel::Result<Redirect> {
    let today = brain::today(laravel::now().timestamp());
    let op = ListOp {
        action: form.action,
        text: form.text.unwrap_or_default(),
        n: form.n,
        to: form.to,
        item: form.item.unwrap_or_default(),
    };
    let what = if op.action == "add" {
        op.text.clone()
    } else {
        op.item.clone()
    };
    let file = form.file;
    let outcome = writes::run(&brain, move |brain| Ok(brain.change_list(&file, &op, today))).await??;
    writes::done(outcome, &format!("Liste mise à jour : {what}"))
}
