use laravel::config::Section;
use laravel::prelude::*;

use crate::brain::{self, TodoRef};
use crate::config::brain::Brain;
use crate::http::handlers::writes;

#[laravel::input]
#[validate(anyone)]
pub struct StoreCheckin {
    #[validate(required, max_length(1024))]
    id: String,
    #[validate(required, max_length(40))]
    hash: String,
    #[serde(default)]
    done: bool,
}

/// Validates a routine for today, or takes the validation back.
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreCheckin>) -> laravel::Result<Redirect> {
    let today = brain::today(laravel::now().timestamp());
    let routine = TodoRef {
        id: form.id,
        hash: form.hash,
    };
    let done = form.done;
    let (text, outcome) = writes::run(&brain, move |brain| {
        let text = brain.todo_text(&routine);
        Ok((text, brain.check_in(&routine, today, done)))
    })
    .await??;
    let message = if done {
        format!("Validée : {text}")
    } else {
        format!("Plus validée aujourd'hui : {text}")
    };
    writes::done(outcome, &message)
}
