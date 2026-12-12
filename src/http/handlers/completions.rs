use laravel::config::Section;
use laravel::prelude::*;

use crate::brain::{self, TodoRef};
use crate::config::brain::Brain;
use crate::http::handlers::writes;

#[laravel::input]
#[validate(anyone)]
pub struct StoreCompletion {
    #[validate(required, max_length(1024))]
    id: String,
    #[validate(required, max_length(40))]
    hash: String,
}

/// Ticks a todo: done today.
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreCompletion>) -> laravel::Result<Redirect> {
    let today = brain::today(laravel::now().timestamp());
    let todo = TodoRef {
        id: form.id,
        hash: form.hash,
    };
    let (text, outcome) = writes::run(&brain, move |brain| {
        let text = brain.todo_text(&todo);
        Ok((text, brain.tick(&todo, today)))
    })
    .await??;
    writes::done(outcome, &format!("Fait : {text}"))
}
