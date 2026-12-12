use laravel::config::Section;
use laravel::prelude::*;

use crate::brain::{self, TodoRef};
use crate::config::brain::Brain;
use crate::http::handlers::writes;

#[laravel::input]
#[validate(anyone)]
pub struct StorePostponement {
    #[validate(required, max_length(1024))]
    id: String,
    #[validate(required, max_length(40))]
    hash: String,
    #[validate(required, max_length(10))]
    day: String,
}

/// Moves a todo to a later day (« Reporter à… »).
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StorePostponement>) -> laravel::Result<Redirect> {
    let today = brain::today(laravel::now().timestamp());
    let todo = TodoRef {
        id: form.id,
        hash: form.hash,
    };
    let day = form.day.clone();
    let (text, outcome) = writes::run(&brain, move |brain| {
        let text = brain.todo_text(&todo);
        Ok((text, brain.postpone(&todo, &day, today)))
    })
    .await??;
    writes::done(
        outcome,
        &format!("Reportée au {} : {text}", brain::due_label(&form.day, today)),
    )
}
