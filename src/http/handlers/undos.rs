use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;

use crate::config::brain::Brain;
use crate::http::handlers::writes::{self, Toast};

#[laravel::input]
#[validate(anyone)]
pub struct StoreUndo {
    #[validate(required, max_length(40))]
    sha: String,
}

/// Reverts one cockpit commit (« Annuler »).
pub async fn store(brain: Section<Brain>, Valid(form): Valid<StoreUndo>) -> laravel::Result<Redirect> {
    let toast = match writes::run(&brain, move |brain| brain.undo(&form.sha)).await? {
        Ok(_) => Toast {
            message: "Annulé.".into(),
            ..Toast::default()
        },
        Err(error) => writes::refused(error)?,
    };
    inertia::flash("toast", toast)?;
    Ok(Redirect::back())
}
