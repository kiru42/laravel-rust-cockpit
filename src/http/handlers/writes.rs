//! Turns the outcome of a brain write into what the page shows: a toast with « Annuler », or the reason in plain
//! French.

use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;

use crate::brain::{self, Commit, Error};
use crate::config::brain::Brain;

/// The flashed message a page shows after a write. `undo` is the commit « Annuler » reverts.
#[derive(Debug, Default, Serialize)]
pub struct Toast {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub undo: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
}

/// Runs a write on the brain off the async runtime (git and files are blocking).
pub async fn run<T: Send + 'static>(
    brain: &Section<Brain>,
    write: impl FnOnce(brain::Brain) -> Result<T, Error> + Send + 'static,
) -> laravel::Result<Result<T, Error>> {
    let brain = brain.open();
    Ok(tokio::task::spawn_blocking(move || write(brain)).await?)
}

/// Flashes the outcome of a write and sends the browser back.
pub fn done(outcome: Result<Commit, Error>, message: &str) -> laravel::Result<Redirect> {
    let toast = match outcome {
        Ok(commit) if commit.sha.is_empty() => Toast {
            message: "Rien n'a changé.".into(),
            ..Toast::default()
        },
        Ok(commit) => Toast {
            message: message.into(),
            undo: commit.sha,
            ..Toast::default()
        },
        Err(error) => refused(error)?,
    };
    inertia::flash("toast", toast)?;
    Ok(Redirect::back())
}

/// The toast of a refused write; an unexpected failure stays an error.
pub fn refused(error: Error) -> laravel::Result<Toast> {
    match reason(&error) {
        Some(reason) => Ok(Toast {
            error: reason.into(),
            ..Toast::default()
        }),
        None => Err(error.into()),
    }
}

/// The plain French reason of a refused write (None: an unexpected failure).
pub fn reason(error: &Error) -> Option<&'static str> {
    Some(match error {
        Error::EditedOutside => "Ce fichier est en cours de modification ailleurs : réessaie dans un instant.",
        Error::Stale => "La page n'était plus à jour : recharge et réessaie.",
        Error::NotCockpit => "Ce changement ne vient pas du cockpit : rien n'a été annulé.",
        Error::CannotUndo => "Impossible d'annuler : le fichier a changé depuis.",
        Error::NotEnoughPoints => "Pas assez de points pour cet échange.",
        Error::Invalid | Error::BadInput | Error::NotFound => "Cette demande n'est pas valide.",
        _ => return None,
    })
}
