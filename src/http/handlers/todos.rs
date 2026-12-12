use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::brain::{self, NewTodo, TodoEdit, TodoRef};
use crate::config::brain::Brain;
use crate::http::handlers::writes;

pub async fn index(brain: Section<Brain>) -> laravel::Result<Page> {
    let brain = brain.open();
    let (todos, folders) =
        tokio::task::spawn_blocking(move || Ok::<_, brain::Error>((brain.todos()?, brain.folders()?))).await??;
    let today = brain::today(laravel::now().timestamp());
    let agenda = brain::plan(todos, today);

    Ok(inertia::render(
        "Todos/Index",
        props! {
            today => today.to_string(),
            overdue => agenda.overdue,
            "todayTodos" => agenda.today,
            upcoming => agenda.upcoming,
            undated => agenda.undated,
            folders,
            moves => brain::moves(today),
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreTodo {
    #[validate(required, max_length(512))]
    folder: String,
    #[validate(required, max_length(500))]
    text: String,
    #[validate(max_length(10))]
    due: Option<String>,
    #[validate(max_length(10))]
    est: Option<String>,
}

/// Adds a todo to an area or project (« Nouvelle todo »).
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreTodo>) -> laravel::Result<Redirect> {
    let message = format!("Ajoutée : {}", form.text);
    let new = NewTodo {
        folder: form.folder,
        text: form.text,
        due: form.due.unwrap_or_default(),
        est: form.est.unwrap_or_default(),
    };
    let outcome = writes::run(&brain, move |brain| Ok(brain.add_todo(&new))).await??;
    writes::done(outcome, &message)
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateTodo {
    #[validate(required, max_length(1024))]
    id: String,
    #[validate(required, max_length(40))]
    hash: String,
    #[validate(required, max_length(500))]
    text: String,
    #[validate(max_length(10))]
    due: Option<String>,
    #[validate(max_length(10))]
    est: Option<String>,
}

/// Rewrites a todo's text, due and estimate (« Modifier »).
pub async fn update(brain: Section<Brain>, Valid(form): Valid<UpdateTodo>) -> laravel::Result<Redirect> {
    let message = format!("Modifiée : {}", form.text);
    let todo = TodoRef {
        id: form.id,
        hash: form.hash,
    };
    let edit = TodoEdit {
        text: form.text,
        due: form.due.unwrap_or_default(),
        est: form.est.unwrap_or_default(),
    };
    let outcome = writes::run(&brain, move |brain| Ok(brain.edit_todo(&todo, &edit))).await??;
    writes::done(outcome, &message)
}
